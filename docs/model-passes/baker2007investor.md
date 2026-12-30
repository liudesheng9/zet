# Post-Digest Model Passes Report: `baker2007investor`

- Owner: Xingtong Chen
- Generated: 2026-12-30 08:05 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 18 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-30)

Backup: `D:\zt\backups\zt-before-econ23-organize-20261230.sqlite3` (taken by the main session). Scratch: `D:\zt-digest\_post\econ23\baker2007investor\`.

**Source divisions.** `book.zh.md` gives every heading at one level (`##`), so the hierarchy follows the paper's own preambles ("在本节末尾…", "随后，我们描述一个综合…指数"): untitled introduction; 投资者情绪对股票的理论效应 (情绪跷跷板 with 图 1; 排除其他解释); 度量投资者情绪 (潜在的情绪代理变量; 情绪指数 with 图 2; 该指数能否捕捉主要情绪波动？直观检验; 共同基金资金流 with 图 3); 使用情绪解释当期收益率 (定义具投机性、难以套利的股票; 情绪贝塔 with 图 4; 总体效应); 使用情绪预测股票收益率 (横截面可预测性 with 图 5; 总体可预测性 with 图 6); 结论 (with 致谢); 参考文献. A call that could go the other way: 共同基金资金流 is read as the last subsection of 度量投资者情绪 (the next section opens "有了情绪变化指数和资金流序列").

**Final top line** (Cards per branch):

| Top | Division | Cards |
| --- | --- | --- |
| 1 | 引言 (structure Card `1|e`) | 7 |
| 2 | 投资者情绪对股票的理论效应 (concept Model Card `2|a`; theory notes `2|b`, 情绪跷跷板 `2|c`, 排除其他解释 `2|d`) | 14 |
| 3 | 度量投资者情绪 (代理变量 `3|a`, 情绪指数 `3|b` with the empirical Model Card `3|b|b`, 直观检验 `3|c`, 共同基金资金流 `3|d` with the empirical Model Card `3|d|c`) | 76 |
| 4 | 使用情绪解释当期收益率 (empirical Model Card `4|a`; `4|b`, `4|c`, `4|d`) | 50 |
| 5 | 使用情绪预测股票收益率 (new section Card; `5|a`, `5|b`) | 9 |
| 6 | 结论 | 3 |
| 7 | 术语表 | 61 |
| 8 | 参考文献 | 54 |

274 Cards before, 275 after: one new section Card (`5`, 使用情绪预测股票收益率), created because the four digest groups gave four group Cards for five divisions with subdivisions. No demote.

**Crossers and how they were settled.**
- Group 1 held the introduction, the theory and the seesaw in one Direct chain: `1|c..1|c|1` stay under old `1`, rewritten as 引言. Old `1|c|2..1|c|5` (theory) and `1|c|6..1|c|7` (情绪跷跷板) went under old `2` (now the theory lead), with the concept Model Card old `1|d` as its first Side branch → `2|a`.
- Group 2 held 排除其他解释 and the whole of 度量投资者情绪: old `2|a` (排除其他解释) stays under old `2` → `2|d`. Old `2|a|1` (with the proxy chain and the LTCM Event), `2|a|2..2|a|6` (情绪指数) and `2|a|7..2|a|8` (直观检验, five Event Cards) went under old `3` (now 度量投资者情绪); the index Model Card old `2|d` went beside the 情绪指数 head → `3|b|b`.
- Group 3 held 共同基金资金流, the three subsections of 使用情绪解释当期收益率 and 横截面可预测性: old `3|a` stays under old `3` as 共同基金资金流 (`3|d`, with the fund-flow Model Card old `3|n` → `3|d|c`). Old `3|a|1`, `3|a|2..3|a|3` and `3|a|4` went under old `4` (now 使用情绪解释当期收益率) with the Model Card old `3|o` first → `4|a`. Old `3|a|5` went under the new Card `5`.
- Group 4 held 总体可预测性 and 结论: old `4|a..4|a|1` went under the new Card `5` → `5|b`; the conclusion note old `4|a|2` moved onto the top line as `6`, with old `4|a|3` (and the 致谢 Card) as its Side branch.
- All 18 Finding Cards moved beside the note that reports them (each names it in its `这一结果印证` line); the Event Cards already stood beside their notes.

**Leads written** (all `rewrite`): `1` 引言, `2` theory, `3` 度量投资者情绪, `4` 使用情绪解释当期收益率, `5` 使用情绪预测股票收益率 (new); `6` 结论 retitled; the root index and the structure Card `1|e` rewritten to the new top line. No subsection has subdivisions of its own.

**Corrections of text a move made false**: the `来源` lines of the 18 Finding Cards named the old group Card (`[[baker2007investor/N]] …`); now `[[baker2007investor]] …`.

**Source corrections**: `6` (结论) said the approach is summarized by the seesaw "of 第1部分"; the source says 图 1 (`book.zh.md` §结论: "图1中的情绪跷跷板图示"). Corrected to "图 1 的". Spot checks of the fund-flow correlations (0.16, 0.36), the market correlations (0.43, 0.32) and 图 6 (−0.41, −0.34, 2.75, 1.18) agree with the source.

**Gates**: `check.mjs`: top line only, `274 Cards before, 275 now` (the new section Card), no fault; `zt-check --tree baker2007investor`: no fault; `term-link -Step relink`: cards_changed 0, complete true, cards_refused 0; `-PlanOnly`: cards_changed 0, complete true, cards_refused 0.

**Cited Links (2026-12-30).** The 另见 Links of the Cited list now point at the Card that holds the cited passage (map: `D:/zt-digest/_post/econ23/cited/baker2007investor/map.json`; the line numbers are those of the bilingual source file that the Cited plan read, scholar file 8507, not `book.zh.md`). 130 place lines in 53 Cited Cards retargeted, 0 kept, 0 without a line number; Term Cards carry no such Links. `addlink.mjs plan`: 0 place lines without a 另见 Link. Gates: term-link relink then -PlanOnly cards_changed 0, complete true, cards_refused 0; zt-check --tree no fault.

## Post-digest Stage 2: illustrate (2026-12-30)

N/A — no formal models (every Model Card of this book is a concept or empirical model).

## Claude's explanation cards (2026-12-30)

Backup: `D:\zt\backups\zt-before-econ23-explain-20261230.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|a` | concept | `2\|a\|b` | 0 | 1 |
| `3\|b\|b` | empirical | `3\|b\|b\|d` | 1 | 3 |
| `3\|d\|c` | empirical | `3\|d\|c\|d` | 1 | 2 |
| `4\|a` | empirical | `4\|a\|d` | 1 | 3 |

16 cards in all. Gate: `explain-model.mjs check` 4 models, 16 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `2|a|a`: 设定卡只交代两类交易者与研究背景，无显示式；其内容已在直觉卡 001 与机制卡 002 中读过。
- `3|b|b|a|3|a`: 宏观正交化规格的作用与结果（去宏观前后几乎相同）已在直觉卡 003 中说明。
- `3|b|b|a|3|b`: 变化指数与水平指数同构，读法见 005；其载荷差异在 004 与 006 中讨论。
- `3|d|c|a|3|a`: 第二主成分与基准同构，其含义在直觉卡 008 与估计卡 011 中读过。
- `3|d|c|a|3|b`: 相关规格只计算两个相关系数，读法写在估计卡 011 中。
- `4|a|a|3|a`: 与基准情绪贝塔回归同构，只换解释变量；读法见 014。
- `4|a|a|3|b`: 与基准情绪贝塔回归同构，只换解释变量；读法见 014。
- `4|a|a|3|c`: 当期相关规格只给出相关系数，不另写卡。
- `4|a|a|3|d`: 两态条件均值规格的读法写在直觉卡 012 与估计卡 016 的对照中。
- `4|a|a|3|d|a`: 四态条件均值规格的读法写在估计卡 016 中。

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Left as it is:** `3|d|c|a|3` (notgiven list; also `3|d|c|a|3|b`): these are principal-component and correlation specification cards. The paper reports only loadings (Figure 3) and the correlations 0.16 and 0.36 with significance words, and prints no standard error or t statistic, so '标准误：未报告' is true.

## Final term-link convergence (2026-12-30)

After all three stages and the corrections, `zt-digest term-link -Step relink -CitationKey baker2007investor` then `-PlanOnly`: `ok  baker2007investor changed 16 added 68 repaired 0 refused 0 | plan 0 true` (plan: cards_changed, complete). `zt-check --tree`, settings, network, model and chart checks are the same as before the explanation pass.
