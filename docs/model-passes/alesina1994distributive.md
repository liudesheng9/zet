# Post-Digest Model Passes Report: `alesina1994distributive`

- Owner: Xingtong Chen
- Generated: 2026-12-26 08:29 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `zero_move_hygiene` | reasons=['zero_move_hygiene'] |
| Step 7b Stage 4 Import | `ok` | rounds=1 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 8 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-26)

- Backup: `D:\zt\backups\zt-before-econ40-organize-20261226.sqlite3` (taken by the main session before the stage).
- Source divisions (`D:\zt-digest\alesina1994distributive\book.zh.md`): 引言 (with the 引用信息 front matter of the repository copy; the paper's introduction has no heading); I. 理论 (opening part, A. 增长的决定因素, B. 要素所有权异质性下的政策偏好, C. 多数投票下的政策选择); II. 实证证据 (Tables I and II); III. 结语; 附录 1, 附录 2, 附录 3 (country lists).
- Digest shape found: two groups. Group 1 held 引言, §I and §II in one chain, two Model Cards `1|d`, `1|e` and eleven Findings `1|f`–`1|p` at its end; group 2 held §III and the three appendices in one chain.

Final top line (Card count of each top Card's own branch):

| # | Card | Cards |
|---|---|---|
| 1 | 引言：初始不平等经由分配冲突压低长期增长 (structure Card `1|q`) | 6 |
| 2 | I. 理论：中位选民与平均禀赋的差距越大，均衡资本税越高，增长越低 | 46 |
| 3 | 实证检验设计：样本选择、基尼系数数据与联立性处理 (§II, with the empirical model) | 69 |
| 4 | III. 结语：再分配冲突通常损害增长，分配内生时选民面临动态选择 | 3 |
| 5 | 附录 1 列出高质量样本 46 国的收入基尼系数年份 | 1 |
| 6 | 附录 2 在更大样本中补入 24 个非民主政体国家 | 1 |
| 7 | 附录 3 列出土地基尼系数样本 49 国及衡量年份 (with the end-of-paper affiliation Card) | 2 |
| 8 | 术语表 | 66 |
| 9 | 参考文献 | 36 |

- Crossers and how they were settled: group 1 → its Card kept 引言; the §I chain went to the top line under its first note `1|c|3`, with A, B, C as Side branches; the §II chain went to the top line under its first note `1|c|8`. Group 2 → its Card kept §III (the largest of its four divisions); each appendix note went to the top line as its own top Card. Findings: the 41-country correlation (0.35) beside the §II design note `3`; the Table I results (`3|b|b`–`|i`) beside the Table I note `3|b`; the two democracy results beside the footnote-13 note `3|b|a`.
- Model Cards (none edited): `异质要素禀赋与资本税内生增长的政治均衡模型` (formal, 38) `1|d` → `2|e`, Side of the §I lead; `收入与土地不平等对跨国经济增长影响的实证回归` (empirical, 53) `1|e` → `3|c`, Side of the §II head.
- Leads: `rewrite` of the group Cards into `1` (引言) and `4` (§III); `demote` at §I (new summary `2`; the opening note became `2|a` with its continuation `2|a|a`; A `2|b`, B `2|c`, C `2|d`, the model `2|e`), +1 Card. The root index and the structure Card `1|q` were rewritten to the new top line.
- Sentences a move made false, corrected: the source lines of the eleven Findings linked the old group Card `1` (now 引言) with "§II"; they now cite `[[alesina1994distributive]] §II`.
- Source corrections: none (the Table I numbers checked against §II, e.g. 0.8 points per standard deviation of the land Gini).
- Gates: `check.mjs` → top line as above, `230 Cards before, 231 now` (the demote), no other fault; `zt-check --tree alesina1994distributive` → `no fault`; `term-link -Step relink` → cards_changed 0, complete true, cards_refused 0; `-PlanOnly` → cards_changed 0, complete true, cards_refused 0.

**Cited Links (2026-12-26).** The 另见 Links of the Cited list now point at the subsection or note Card that holds the cited passage (map: `D:/zt-digest/_post/econ40/cited/alesina1994distributive/map.json`; line numbers are those of the bilingual source file named in the Cited plan). 70 place lines in 24 Cited Cards retargeted (§I opening → `2|a` 12, §II → `3` 36, Table I → `3|b` 2, footnote 13 and the democracy discussion → `3|b|a` 8, Table II → `3|b|1` 6, appendix sources → `5` 4 and `6` 2), 38 already right, 0 kept as deeper Links, 0 without a line number. 2 place lines in 1 Card had no 另见 Link and got one (footnote 5 → §I.B `2|c`). Term Cards carry no such Links. Gates: term-link relink then -PlanOnly cards_changed 0, complete true, cards_refused 0; zt-check --tree no fault.

## Post-digest Stage 2: illustrate (2026-12-26)

- Backup: `D:\zt\backups\zt-before-econ40-illustrate-20261226.sqlite3` (taken by the main session before the stage).
- Head (formal): `alesina1994distributive/2|e`.
- Module: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\alesina1994distributive-2_e.mjs`. The paper gives no parameter values: every curve is computed from the model's own equations (3), (11), (12) and (15)–(18) with α = 1/2, A = 2, ρ = 0.1, stated in the caption (示意, named ticks τ*, τ^m, γ(τ*) only).
- Figures: 6. Model Card `2|e` (three parts: the order of moves and the backward solution order; the causal structure from σ^m, α, A, ρ through τ^m, g, r(τ) − τ and ω(τ)k to γ(τ^m) and the time-invariant distribution, with the voters' anticipation as feedback; the comparative statics: γ(τ) with τ* and τ^m under a σ^m slider, τ^i against σ^i solved from (15)–(16), and four result panels). `|a` the economy (capital, unskilled labour and public services → one good; the government's tax finance). `|a|b` the degrees of (1) (k and g together of degree one) and the balanced budget (2) loop. `|a|b|a` the one remaining tool (linear capital tax τ) against the struck-out confiscation, progressive tax and labour tax, and the one-dimensional policy line. `|a|b|b` the three restrictions and the marginal-product pricing. `|a|c` the σ^i number line, income (8) as labour plus capital income, and problem (9).
- 直觉: 0 written; the 5 digest-written 直觉 sections of the setting and assumption cards were read and kept. No 定义 part; the 均衡定义, 判据 and 解概念 cards (`|a|d`, `|a|e`, `|a|f`) got no figure (optional).
- Fix during the pass: the first `|a|b|b` figure wrote $w$, which the notation card first places in `|a|d`; check-settings reported `first`. The figure now says 工资 without the symbol.
- Gates: `zt-check --model alesina1994distributive/2|e --charts` → 6 chart(s) in 38 card(s); 0 lint fault(s); 0 card(s) without a figure; 0 card(s) without a full 直觉. `verify.mjs --model` → 0 lint fault(s); 0 render failure(s) (light and dark). `qa-box.mjs --key alesina1994distributive` → 0/6 charts faulty. `check-settings.mjs` → settings: all in the setting part, as a dependency tree. `term-link -Step relink` → cards_changed 0, complete true, cards_refused 0; `-PlanOnly` → the same.

## Claude's explanation cards (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-explain-20261226.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|e` | formal | `2\|e\|d` | 11 | 2 |
| `3\|c` | empirical | `3\|c\|e` | 1 | 4 |

20 cards in all. Gate: `explain-model.mjs check` 2 models, 20 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `2|e|a`: 总设定卡只作文字概述，没有式子；其内容由 直觉 卡与 解读 (1)、(7) 读出
- `2|e|a|b|a`: 假设 1 不含式子；它对税制的限制在 直觉 卡“结论靠什么成立”中读出
- `2|e|a|b|b`: 假设 2 不含式子；边际产出定价与 l=1 在 解读 (3) 中读出
- `3|c|a|3|a`: 只把基准改为 TSLS；工具的含义与 2.8 倍的系数差在假设 1 的解读卡中讲明
- `3|c|a|3|b`: 只把样本扩大到 70 国，变异来源与问题不变
- `3|c|a|3|c`: 扩大样本加 TSLS，工具同表 I (2)，已由假设 1 的解读卡读出
- `3|c|a|3|d`: 只把收入基尼换成土地基尼，同一回归形式；其估计由 解读 −5.50 读出
- `3|c|a|3|e`: 两基尼同时放入，回归形式不变；其估计在 解读 −5.50 与 解读 −6.41 中读出
- `3|c|a|3|f`: 只加民主交互项；其估计由 解读 0.12 读出
- `3|c|a|3|g`: 只加民主虚拟变量；其估计在 解读 0.12 中读出
- `3|c|a|3|h`: 同一回归，窗口改为 1970–1985；窗口后移的理由由 解读 −6.41 与 −5.71 读出
- `3|c|a|3|h|a`: 1970–1985 窗口的扩大样本，只换样本
- `3|c|a|3|h|b`: 1970–1985 窗口的土地基尼单列，只换指标
- `3|c|a|3|h|c`: 1970–1985 窗口两基尼联合；其估计由 解读 −6.41 与 −5.71 读出
- `3|c|a|3|h|d`: 1970–1985 窗口加民主交互项，与表 I (7) 同理
- `3|c|a|3|h|e`: 1970–1985 窗口加民主虚拟变量，与表 I (8) 同理

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** t statistics labelled 标准误 in 16 estimate cards (`3|c|a|4|b` to `3|c|a|4|h`, `3|c|a|5|a`, `3|c|a|5|b`, `3|c|a|6|b` to `3|c|a|6|h`): Tables I and II print t statistics in parentheses (table notes, book.zh.md lines 373 and 409). Each field now reads "- 标准误：表中没有给出，括号内是t 统计量 <n>。", and the result table of the Model Card `3|c` labels its five values "t 统计量" instead of "标准误". The significance statements were already right (the low-ratio entries `3|c|a|5|a`, `3|c|a|5|b`, `3|c|a|6|g`, `3|c|a|6|h` say 不显著).
- **Left as it is:** `3|c|a|4|d` keeps the printed coefficient 3.58 with t = -1.81 and its note that the minus sign is missing. The English source prints the same 3.58(-1.81), and the text says the income Gini of column (3) has the expected negative sign at the 10 percent level. The PDF page was not checked.
