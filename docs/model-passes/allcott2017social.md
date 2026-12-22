# Post-Digest Model Passes Report: `allcott2017social`

- Owner: Xingtong Chen
- Generated: 2026-12-22 02:32 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=6, same_true=0, synced_terms=0 / 9 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-21)

- Backup: `D:\zt\backups\zt-before-econ20-organize-20261221.sqlite3` (taken by the main session before the batch).
- Source divisions (`D:\zt-digest\allcott2017social\book.zh.md`, all headings at one level in the OCR): 引言 (untitled); 背景：假新闻市场 (subsections 定义与历史, 谁在生产假新闻？, 假新闻模型); 假新闻的真实数据 (subsections 假新闻数据库, 选后调查, 作为政治信息来源的社交媒体, 假新闻的党派倾向, 假新闻的接触程度, 谁相信假新闻？); 结论. The nesting follows the empty parent headings (背景, 真实数据 open directly on a subheading) and the introduction's road map ("economics of fake news", then "new data": first … fourth). A call that could go the other way: the four empirical subsections could stand as top-level sections.
- Final top line (Cards per top Card):
  - `1` 引言：2016 年大选后假新闻引发争议，本文给出经济学框架与四项实证发现 (7)
  - `2` 背景：假新闻市场——低成本、难辨真伪与党派偏好使假新闻在均衡中出现 (22; Side branches 定义与历史 `2|a`, 谁在生产假新闻？ `2|b`, 假新闻模型 `2|c` with conceptual Model Card `2|c|a`)
  - `3` 假新闻的真实数据：假新闻偏向 Trump，人均接触一篇至数篇，党派立场左右信与不信 (118; 数据库 `3|a`, 选后调查 `3|b` with Model Card `3|b|c`, 社交媒体 `3|c`, 党派倾向 `3|d`, 接触程度 `3|e` with Model Card `3|e|b`, 谁相信 `3|f` with Model Cards `3|f|a` (表 1), `3|f|b` (表 2))
  - `4` 结论：假新闻对选票份额的影响约为百分之零点零几，平台治理引出谁来仲裁真相 (6)
  - `5` 术语表 (36), `6` 参考文献 (73)
- Crossers and how they were settled: group 1 (引言 + 定义与历史 + 谁在生产) kept 引言 and sent its two background subsections to group 2's Card; group 2 (模型 + 数据库 + 选后调查 + 社交媒体) kept 假新闻模型 and sent its three data subsections to group 3's Card. No new Card was needed: the four group Cards became the four division leads. The conceptual model `2|c|a` cites the introduction (s01:19) but starts properly in 假新闻模型; it is filed there. All 21 Finding Cards moved beside the note each names in its "印证" line; the five Event Cards stayed beside their notes.
- Leads: `/1`, `/2`, `/3`, `/4` rewrite (old digest group summaries → division leads with 小节索引). Root index and structure Card `1|g` rewritten.
- Source check: key numbers of the leads and Findings checked against the text (1,208 respondents, 41.8% vs 10.1%, 115/41 stories and 30.3/7.6 million shares, 0.64 and 1.14 per adult, 17.2 and 14.7 points, 32% trust); no contradiction found. Note: Figure 4 (most important news source) is printed inside 党派倾向 but belongs to 社交媒体; `3|d` says so itself, and the §真实数据 lead indexes Figure 4 under 社交媒体.
- Gates: `check.mjs` — 263 Cards before and now, `no fault`; `zt-check --tree allcott2017social` (run under the lock, since sibling writes made the read view change) — `no fault`; `term-link -Step relink` then `-PlanOnly` — `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2026-12-21).** The 另见 Links of the Cited list now point at the Card that holds the cited passage (map: `D:\zt-digest\_post\econ20\cited\allcott2017social\map.json`, source line numbers of the bilingual source file that the Cited plan read). 197 place lines in 70 Cited Cards retargeted, 0 kept, 0 without a line number; Term Cards carry no such Links. Footnote 5 (lines 422/424) maps to 3|e|3, where Stage 1 filed it. Gates: term-link relink then -PlanOnly cards_changed 0, complete true, cards_refused 0; zt-check --tree no fault.

## Post-digest Stage 2: illustrate (2026-12-21)

N/A: the book has no formal Model Card (its models are concept or empirical models), so Stage 2 does not apply.

## Claude's explanation cards (2026-12-21)

Backup: `D:\zt\backups\zt-before-econ20-explain-20261221.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|c\|a` | concept | `2\|c\|a\|b` | 0 | 1 |
| `3\|b\|c` | concept | `3\|b\|c\|b` | 0 | 1 |
| `3\|e\|b` | empirical | `3\|e\|b\|d` | 1 | 3 |
| `3\|f\|a` | empirical | `3\|f\|a\|c` | 1 | 2 |
| `3\|f\|b` | empirical | `3\|f\|b\|d` | 1 | 3 |

18 cards in all. Gate: `explain-model.mjs check` 5 models, 18 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `2|c|a|a`: 设定卡不含显示式；读者、媒体与假新闻生产者的设定已在直觉卡与机制解读中说明
- `3|b|c|a`: 设定卡不含显示式；调查设计已在直觉卡与机制解读中说明
- `3|e|b|a|2|a`: 分享量外推只是一次乘除，已在直觉卡的例子中算出
- `3|e|b|a|2|b`: 网站流量基准只是一次除法，已在直觉卡的例子中算出
- `3|e|b|a|2|c`: 差分线性外推已在 1.14 篇的估计解读中逐步说明
- `3|f|a|a|2|a`: 只缩小样本与回归元，读法与基准式相同
- `3|f|a|a|2|b`: 只缩小样本与回归元，读法与基准式相同
- `3|f|a|a|2|c`: 只把样本限于假标题，结果在基准式与社媒估计的解读中说明
- `3|f|a|a|2|d`: 只把样本限于真标题，结果在基准式与社媒估计的解读中说明
- `3|f|b|a|2|a`: 约束两系数相等，结果在 0.161 的估计解读中说明
- `3|f|b|a|2|a|a`: 交互调节规格，结果在隔离度交互项的估计解读中说明
