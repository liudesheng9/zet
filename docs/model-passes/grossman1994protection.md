# Post-Digest Model Passes Report: `grossman1994protection`

- Owner: Xingtong Chen
- Generated: 2026-12-26 08:29 UTC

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

## Post-digest Stage 1: literature organize (2026-12-26)

- Backup: `D:\zt\backups\zt-before-econ40-organize-20261226.sqlite3` (taken by the main session before the stage).
- Source divisions (`D:\zt-digest\grossman1994protection\book.zh.md`): 摘要 and 引言 (untitled); I. 概述; II. 正式分析框架; III. 保护的结构; IV. 政治献金; V. 为何游说集团可能偏好贸易政策; VI. 总结与扩展; References. No section has subsections.
- Digest shape found: three groups. Group 1 = 摘要/引言 + §I + §II (one chain `1|c` … `1|c|14`, the Model Card `1|d`, four PAC Finding Cards `1|e`–`1|h` and the structure Card `1|i` at the end); group 2 = §III–§V (chain `2|a` … `2|a|15`); group 3 = §VI (chain `3|a` … `3|a|6`).

Final top line (Card count of each top Card's own branch):

| # | Card | Cards |
|---|---|---|
| 1 | 引言：特殊利益集团以政治献金购买贸易保护，政府在献金与选民福利之间权衡 (old group 1 Card, with the abstract; structure Card `1|i`) | 8 |
| 2 | 概述：小型经济体、专用投入品与外生游说集团 (§I note) | 10 |
| 3 | 正式框架：消费者偏好、需求函数与间接效用 (§II note) | 51 |
| 4 | III. 保护的结构：菜单拍卖均衡遵循修正拉姆齐法则 (old group 2 Card) | 12 |
| 5 | 均衡献金的多重性与真实纳什均衡的基准福利水平选择 (§IV note) | 7 |
| 6 | 为何游说集团可能偏好低效的贸易政策而非高效转移工具 (§V note) | 5 |
| 7 | VI. 总结与扩展：政治献金是影响政策的工具，框架可推广到中间商品与大国政策互动 (old group 3 Card) | 8 |
| 8 | 术语表 | 66 |
| 9 | 参考文献 | 23 |

- Crossers and how they were settled: group 1 → the old group Card became the 引言 Card with the four-note 引言 chain; the first §I note and the first §II note went to the top line as heads, each with the rest of its section's chain beside it. The four PAC Finding Cards went beside the PAC note `2|a` (three) and beside its footnote 2 Card (`2|a|a|a`, the 255-incumbent count). Group 2 → the old group Card became the §III Card with the six-note §III chain; the first §IV note and the first §V note went to the top line with the rest of their chains. Group 3 → the old group Card became the §VI Card.
- Model Card (address, depth after the move): `保护待售共同代理菜单拍卖模型：政治献金、修正拉姆齐法则与制度偏好` (44, formal) `1|d` → `3|b` (Side of the §II head). The model's source lines start with a preview in the 引言 and the §I overview, but its formal set-up is §II, so it went there; filing it under §I would also be defensible. Not edited.
- Leads: `rewrite` of the three group Cards into `1` (引言 with the abstract), `4` (§III) and `7` (§VI). §I, §II, §IV and §V have no subsections and keep their first note as head; no demote (+0 Cards). The root index and the structure Card `1|i` were rewritten to the new top line.
- Sentences a move made false, corrected: the source lines of the four PAC Finding Cards named the old group Card (`[[…/1]] I`, now the 引言 Card); they now read `来源：[[grossman1994protection]] §I` (`§I 注 2` for `2|a|a|a`).
- Source corrections: none.
- Gates: `check.mjs` → `no fault` (191 Cards before and after); `zt-check --tree grossman1994protection` → `no fault`; `term-link -Step relink` → cards_changed 0, complete true, cards_refused 0; `-PlanOnly` → cards_changed 0, complete true, cards_refused 0.

**Cited Links (2026-12-26).** The 另见 Links now point at the Card that holds the cited passage (map: `D:/zt-digest/_post/econ40/cited/grossman1994protection/map.json`; line numbers of the bilingual source file named in `cited/plan.json`). 52 place lines in 21 Cited Cards retargeted from the three old group Cards to the notes and footnote Cards that hold the passage (引言 `1|c|1`; §I `2|a`, `2|a|a`, `2|a|1|a`, `2|a|2`; §II `3|a|2`; §III `4|a`, `4|a|3`, `4|a|4|a`, `4|a|5|b`; §V `6|a`; §VI `7|a|6`), 0 kept, 0 without a line number. No place line lacked a 另见 Link (addlink plan: 0 lines). Gates: term-link relink then -PlanOnly cards_changed 0, complete true, cards_refused 0; zt-check --tree no fault.

## Post-digest Stage 2: illustrate (2026-12-26)

- Backup: `D:\zt\backups\zt-before-econ40-illustrate-20261226.sqlite3`.
- Head: `grossman1994protection/3|b` (formal Model Card, the protection-for-sale menu auction).
- Module: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\grossman1994protection-3_b.mjs`.
- Figures: 8. The Model Card has three parts: the two-stage menu auction with each player's problem and the backward solution, causal structure, comparative statics. The settings `|a`, `|a|b`, `|a|c`, `|a|d`, `|a|e` and the assumptions `|a|f`, `|a|e|a` have one figure each. The formal axis charts are Proposition 2 itself, t/(1+t) = (I_i − α_L)/(a + α_L)·(z/e), plotted against α_L for organized and unorganized sectors with sliders for a, z/e and α_L (the slider ranges are the figure's own; the paper gives no numbers), the consumer-surplus plot of `|a|b` (示意), and a = (a2/a1)/(1 − a2/a1) for assumption 2. The artifact images of figures 1–3 in the Model Card were left as they were.
- 直觉: the existing digest sections were kept (right and complete), including the 定义 part `|a|1|c`. No new section was written.
- Gates: `zt-check --model --charts` 8 charts, 0 lint faults, 0 Cards without a figure, 0 without a full 直觉; `verify.mjs --model` 0 lint faults, 0 render failures; `qa-box.mjs --key` 0/8 charts faulty; term-link relink and `-PlanOnly` complete true, cards_changed 0, cards_refused 0; `check-settings.mjs` all in the setting part (pre-existing advice lines only). A rerun of the module prints `same` for every Card.

## Claude's explanation cards (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-explain-20261226.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `3\|b` | formal | `3\|b\|d` | 11 | 2 |

14 cards in all. Gate: `explain-model.mjs check` 1 models, 14 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `3|b|a|e`: the **直觉** line 是什么 said the government trades one dollar of contributions for a dollars of gross welfare; by eq. (5) G = ΣC_i + aW, one dollar of gross welfare is worth a dollars of contributions, and the paper (Section III comparative statics) calls a the weight the government attaches to a dollar of aggregate welfare relative to a dollar of campaign funds. The line now says the government counts one dollar of gross welfare as a dollars of contributions, so one dollar of contributions is worth only 1/a dollars of welfare. No other card of the tree repeats the error; check-settings reports the setting part clean (its two balance notes on H|a and H|a|c were there before and concern other cards).
