# Post-Digest Model Passes Report: `rajan1998financial`

- Owner: Xingtong Chen
- Generated: 2026-12-22 02:32 UTC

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

## Post-digest Stage 1: literature organize (2026-12-21)

- Backup: `D:\zt\backups\zt-before-econ20-organize-20261221.sqlite3` (taken by the main session before this stage).
- Source divisions (`D:\zt-digest\rajan1998financial\book.zh.md`): untitled 摘要 and 引言; I. 理论基础与基本检验 (A. 理论基础, B. 基本检验); II. 外部融资依赖度的衡量指标 (A–D); III. 数据 (A. 行业数据, B. 国家数据, C. 金融发展的衡量指标); IV. 金融依赖与经济增长 (only A. 基本回归结果, run in two numbered parts: 1. 变换金融发展的衡量指标, 2. 变换依赖度的衡量指标); V. 其他检验 (A–D); VI. 结论. No appendix.
- Final top line (Cards in each branch): `1` 引言 (11), `2` I. 理论基础与基本检验 (112, with both models), `3` II. 外部融资依赖度的衡量指标 (11), `4` III. 数据 (21), `5` IV. 金融依赖与经济增长 (26), `6` V. 其他检验 (27), `7` VI. 结论 (4), `8` 术语表 (50), `9` 参考文献 (43). 304 Cards before, 306 after (two demotes).
- Call that could go the other way: §IV has one subsection (A) in two numbered parts. The two parts (`5|a`, `5|b`) are Side branches of the §IV lead, and the lead names them §IV.A.1 and §IV.A.2; no separate §IV.A lead was made, because it would repeat the §IV lead.
- Crossers: group 1 (摘要, 引言, §I.A, §I.B) was cut into 引言 (`1|c`–`1|c|5`) and §I (new summary; §I.A chain `2|a`→`2|a|1`, §I.B `2|b`). Group 2 (§II.A–D, §III.A) was cut into the four §II subsections and §III.A. Group 3 (§III.B, §III.C, §IV.A.1, §IV.A.2, §V.A) was cut: §III.B and §III.C joined §III.A under a new §III summary, §IV.A.1 and §IV.A.2 stayed under group 3's lead (now §IV), §V.A went to §V. Group 4 (§V.B–D) gained §V.A and became §V. Group 5 became §VI. Old group leads: 1→引言, 2→§II, 3→§IV, 4→§V, 5→§VI.
- Findings: all 34 Finding Cards stand beside the note their 印证 line names. Their `来源` lines linked old group Cards; they now link `[[rajan1998financial]]` with the section label.
- Models (none edited): `2|a|a` concept (financing-cost wedge, §I.A), `2|b|a` empirical (industry-growth interaction regression, starts at the equation of §I.B).
- Leads: demotes for §I (summary `2`, old §I.A head `2|a`) and §III (summary `4`, old §III.A head `4|a`); rewrites of 引言 `1`, §II `3`, §IV `5`, §V `6`, §VI `7`; root index and structure Card `1|g` rewritten.
- Source corrections (labels contradicted the source headings): the `来源` labels of the Findings now at `6|b|a`–`6|d|…` said §IV.B, §IV.C, §IV.D; the source has these tests in §V.B, §V.C, §V.D (13 Cards corrected). The two Findings on the 1970s and Canadian dependence measures (now beside `5|b|2`) said §III.C; the source reports them in §IV.A.2 (2 Cards corrected).
- Gates: `check.mjs`: "304 Cards before, 306 now" only; `zt-check --tree rajan1998financial`: "no fault"; `term-link -Step relink` then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2026-12-21).** The 另见 Links of the Cited list now point at the Card that holds the cited passage (map: `D:/zt-digest/_post/econ20/cited/rajan1998financial/map.json`; the line numbers are those of the bilingual source file that the Cited plan read). 106 place lines in 42 Cited Cards retargeted, 0 kept, 0 without a line number; Term Cards carry no such Links. Gates: term-link relink then -PlanOnly cards_changed 0, complete true, cards_refused 0; zt-check --tree no fault.

## Post-digest Stage 2: illustrate (2026-12-21)

N/A: the book has no formal Model Card (its models are concept or empirical models), so Stage 2 does not apply.

## Claude's explanation cards (2026-12-21)

Backup: `D:\zt\backups\zt-before-econ20-explain-20261221.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|a\|a` | concept | `2\|a\|a\|b` | 0 | 1 |
| `2\|b\|a` | empirical | `2\|b\|a\|d` | 1 | 7 |

11 cards in all. Gate: `explain-model.mjs check` 2 models, 11 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `2|a|a|a`: 设定卡没有式子；参与者、时点与信息摩擦由直觉卡推理链条第 1 步读出。
- `2|b|a|a|3|a`: 变体规格只把金融发展指标换成私营信贷，式子与方程 (1) 相同，读法见基准规格的解读卡。
- `2|b|a|a|3|b`: 变体规格只把金融发展指标换成 1990 年会计准则，式子与方程 (1) 相同，读法见基准规格的解读卡。
- `2|b|a|a|3|c`: 变体规格只把金融发展指标换成 1983 年会计准则，式子与方程 (1) 相同，读法见基准规格的解读卡。
- `2|b|a|a|3|d`: 变体规格同时放入两个交互项，结果在资本化系数的解读卡中说明。
- `2|b|a|a|3|e`: 变体规格只改用工具变量估计，工具的作用在直觉卡与基准规格的解读卡中说明。
- `2|b|a|a|3|e|a`: 变体规格（年轻企业×会计准则 IV）只换依赖度口径、因变量、样本或加入一个交互项，式子与方程 (1) 相同，读法见基准规格的解读卡；对应结果由各章估计卡解读。
- `2|b|a|a|3|e|b`: 变体规格（成熟企业依赖度 IV）只换依赖度口径、因变量、样本或加入一个交互项，式子与方程 (1) 相同，读法见基准规格的解读卡；对应结果由各章估计卡解读。
- `2|b|a|a|3|e|c`: 变体规格（70 年代依赖度 IV）只换依赖度口径、因变量、样本或加入一个交互项，式子与方程 (1) 相同，读法见基准规格的解读卡；对应结果由各章估计卡解读。
- `2|b|a|a|3|e|d`: 变体规格（加拿大依赖度 IV）只换依赖度口径、因变量、样本或加入一个交互项，式子与方程 (1) 相同，读法见基准规格的解读卡；对应结果由各章估计卡解读。
- `2|b|a|a|3|e|e`: 变体规格（平均规模增速（全））只换依赖度口径、因变量、样本或加入一个交互项，式子与方程 (1) 相同，读法见基准规格的解读卡；对应结果由各章估计卡解读。
- `2|b|a|a|3|e|f`: 变体规格（单位数量增速（全））只换依赖度口径、因变量、样本或加入一个交互项，式子与方程 (1) 相同，读法见基准规格的解读卡；对应结果由各章估计卡解读。
- `2|b|a|a|3|e|g`: 变体规格（平均规模增速（年轻））只换依赖度口径、因变量、样本或加入一个交互项，式子与方程 (1) 相同，读法见基准规格的解读卡；对应结果由各章估计卡解读。
- `2|b|a|a|3|e|h`: 变体规格（单位数量增速（年轻））只换依赖度口径、因变量、样本或加入一个交互项，式子与方程 (1) 相同，读法见基准规格的解读卡；对应结果由各章估计卡解读。
- `2|b|a|a|3|e|i`: 变体规格（平均规模增速（成熟））只换依赖度口径、因变量、样本或加入一个交互项，式子与方程 (1) 相同，读法见基准规格的解读卡；对应结果由各章估计卡解读。
- `2|b|a|a|3|e|j`: 变体规格（单位数量增速（成熟））只换依赖度口径、因变量、样本或加入一个交互项，式子与方程 (1) 相同，读法见基准规格的解读卡；对应结果由各章估计卡解读。
- `2|b|a|a|3|e|k`: 变体规格（加入人力资本交互）只换依赖度口径、因变量、样本或加入一个交互项，式子与方程 (1) 相同，读法见基准规格的解读卡；对应结果由各章估计卡解读。
- `2|b|a|a|3|e|l`: 变体规格（加入人均收入交互）只换依赖度口径、因变量、样本或加入一个交互项，式子与方程 (1) 相同，读法见基准规格的解读卡；对应结果由各章估计卡解读。
- `2|b|a|a|3|e|m`: 变体规格（份额高于中位样本）只换依赖度口径、因变量、样本或加入一个交互项，式子与方程 (1) 相同，读法见基准规格的解读卡；对应结果由各章估计卡解读。
- `2|b|a|a|3|e|n`: 变体规格（份额低于中位样本）只换依赖度口径、因变量、样本或加入一个交互项，式子与方程 (1) 相同，读法见基准规格的解读卡；对应结果由各章估计卡解读。
- `2|b|a|a|3|e|o`: 变体规格（现金流强度交互）只换依赖度口径、因变量、样本或加入一个交互项，式子与方程 (1) 相同，读法见基准规格的解读卡；对应结果由各章估计卡解读。
- `2|b|a|a|3|e|p`: 变体规格（投资强度交互）只换依赖度口径、因变量、样本或加入一个交互项，式子与方程 (1) 相同，读法见基准规格的解读卡；对应结果由各章估计卡解读。
- `2|b|a|a|3|e|q`: 变体规格（现金流与投资并入）只换依赖度口径、因变量、样本或加入一个交互项，式子与方程 (1) 相同，读法见基准规格的解读卡；对应结果由各章估计卡解读。
- `2|b|a|a|3|e|r`: 变体规格（1980 单年现金流与投资）只换依赖度口径、因变量、样本或加入一个交互项，式子与方程 (1) 相同，读法见基准规格的解读卡；对应结果由各章估计卡解读。
- `2|b|a|a|3|f`: 变体规格只把方程 (1) 的残差按行业与国家分组取均值（表 5），不另立估计式；残差反转由第 1 章估计卡记录，直觉卡与基准规格的解读卡已说明其识别。
- `2|b|a|a|3|g`: 变体规格是国家层面的一元交叉回归（资本化比率对加权依赖度），用来讨论反向因果；这一担心由第 4 章低份额子样本的解读卡处理。
- `2|b|a|a|3|h`: 变体规格（年轻企业×总资本化）只换依赖度口径、因变量、样本或加入一个交互项，式子与方程 (1) 相同，读法见基准规格的解读卡；对应结果由各章估计卡解读。
- `2|b|a|a|3|i`: 变体规格（年轻企业×私营信贷）只换依赖度口径、因变量、样本或加入一个交互项，式子与方程 (1) 相同，读法见基准规格的解读卡；对应结果由各章估计卡解读。
- `2|b|a|a|3|j`: 变体规格（年轻企业×会计准则）只换依赖度口径、因变量、样本或加入一个交互项，式子与方程 (1) 相同，读法见基准规格的解读卡；对应结果由各章估计卡解读。
- `2|b|a|a|3|k`: 变体规格（年轻企业×1983 准则）只换依赖度口径、因变量、样本或加入一个交互项，式子与方程 (1) 相同，读法见基准规格的解读卡；对应结果由各章估计卡解读。
- `2|b|a|a|3|l`: 变体规格（年轻企业并入双指标）只换依赖度口径、因变量、样本或加入一个交互项，式子与方程 (1) 相同，读法见基准规格的解读卡；对应结果由各章估计卡解读。

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Left as it is:** `2|b|a|a|5|h|a` already gives the standard errors (0.155 (0.034) and IV 0.165 (0.044), Table 4, book.zh.md:283; its 'not reported' refers to the first stage, which the paper indeed omits); `2|b|a|a|5|j` and `2|b|a|a|5|k` report Table 5 group means of residual growth (book.zh.md:301), which print neither standard errors nor t statistics.
