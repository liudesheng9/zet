# Post-Digest Model Passes Report: `shleifer1993corruption`

- Owner: Xingtong Chen
- Generated: 2026-12-25 11:29 UTC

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
- Source divisions (`D:\zt-digest\shleifer1993corruption\book.zh.md`): 摘要 (untitled); I. 引言; II. 基本模型; III. 腐败的产业组织; IV. 腐败与保密性; V. 结论; References. No section has subsections.
- Digest shape found: two groups. Group 1 held §I–§III as one Direct chain `1|c` … `1|c|11`, the Model Card `1|d` and the structure Card `1|e`. Group 2 held §IV–§V as one chain `2|a` … `2|a|7`, the Model Card `2|b` and two Mauro Finding Cards `2|c`, `2|d` at the end of the group.

Final top line (Card count of each top Card's own branch):

| # | Card | Cards |
|---|---|---|
| 1 | I. 引言：政府制度结构决定腐败水平，保密要求使腐败比税收更具扭曲性 (old group 1 Card; structure Card `1|e`) | 5 |
| 2 | 基本模型设定官员是垄断且个人成本为零的政府物品卖方 (§II note) | 32 |
| 3 | 多种互补政府物品使腐败的市场结构成为关键变量 (§III note) | 8 |
| 4 | IV. 腐败与保密性：保密要求使腐败比税收更具扭曲性 (old group 2 Card) | 19 |
| 5 | 结论一：弱中央政府与地盘主义推高腐败负担 (§V note) | 2 |
| 6 | 术语表 | 38 |
| 7 | 参考文献 | 26 |

- Crossers and how they were settled: group 1 (§I–§III) → the old group Card became the §I Card with the three-note 引言 chain beside it; the first §II note and the first §III note went to the top line as section heads, each with the rest of its section's chain as a Side branch. Group 2 (§IV–§V) → the old group Card became the §IV Card with the six-note §IV chain; the first §V note went to the top line with the second as its Side branch. The Mauro (1993) Finding Cards moved beside the Mauro note `4|a|1` (`4|a|1|a`, `4|a|1|b`).
- Model Cards (address, depth after the move): `政府物品垄断与腐败的产业组织模型` (28, formal) `1|d` → `2|b` (Side of the §II head, where it starts); `腐败与税收类比及保密要求引致的资源扭曲框架` (5, concept) `2|b` → `4|b` (§IV). None was edited.
- Leads: `rewrite` of the group Cards `1` (§I with the abstract) and `4` (§IV). No section has subsections, so §II, §III and §V keep their first note as head; no demote (+0 Cards). The root index and the structure Card `1|e` were rewritten to the new top line.
- Sentences a move made false: none outside the rewritten Cards.
- Source corrections: none.
- Gates: `check.mjs` → `no fault` (131 Cards before and after); `zt-check --tree shleifer1993corruption` → `no fault`; `term-link -Step relink` → cards_changed 0, complete true, cards_refused 0; `-PlanOnly` → cards_changed 0, complete true, cards_refused 0.

**Cited Links (2026-12-26).** The 另见 Links now point at the Card that holds the cited passage (map: `D:/zt-digest/_post/econ40/cited/shleifer1993corruption/map.json`; line numbers of the bilingual source file named in `cited/plan.json`). 72 place lines in 24 Cited Cards retargeted from the two old group Cards to 15 notes of §I–§IV, 0 kept, 0 without a line number. 2 place lines in 1 Cited Card (Downs 1967 in §V) had no 另见 Link and got one to `5`. Gates: term-link relink then -PlanOnly cards_changed 0, complete true, cards_refused 0; zt-check --tree no fault.

## Post-digest Stage 2: illustrate (2026-12-26)

- Backup: `D:\zt\backups\zt-before-econ40-illustrate-20261226.sqlite3`.
- Head: `shleifer1993corruption/2|b` (formal Model Card, the IO model of corruption).
- Module: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\shleifer1993corruption-2_b.mjs`.
- Figures: 6. The Model Card has three parts: pricing order with each party's problem, causal structure, comparative statics. The settings `|a`, `|a|c`, `|a|d` and the assumptions `|a|b`, `|a|d|a` have one figure each. The formal axis charts are the single-good MR=MC plot with a slider for the official price p (示意 linear demand, no numbers on the axes), the plot of total price, bundle sales and total bribe revenue against the number n of independent agencies (from P_n = n/(n+1)·a/b in `2|b|a|2|b`; n = 1 is joint monopoly), the uniform-price plot of `|a|b` and the x1–x2 complementarity plot of `|a|d|a`.
- 直觉: the existing digest sections were kept (right and complete). No new section was written.
- Gates: `zt-check --model --charts` 6 charts, 0 lint faults, 0 Cards without a figure, 0 without a full 直觉; `verify.mjs --model` 0 lint faults, 0 render failures; `qa-box.mjs --key` 0/6 charts faulty; term-link relink and `-PlanOnly` complete true, cards_changed 0, cards_refused 0; `check-settings.mjs` all in the setting part (pre-existing advice lines only). A rerun of the module prints `same` for every Card.

## Claude's explanation cards (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-explain-20261226.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|b` | formal | `2\|b\|c` | 2 | 6 |
| `4\|b` | concept | `4\|b\|b` | 0 | 1 |

11 cards in all. Gate: `explain-model.mjs check` 2 models, 11 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `2|b|a`: 设定根卡没有显示式；官员垄断与零个人成本已在模型的直觉卡“核心机制”中说明
- `2|b|a|b`: 假设 1 没有显示式；无惩罚与统一定价在基准卡和惩罚斜率卡中逐项读出
- `2|b|a|c`: 设定没有显示式；MC=p 与 MC=0 两种成本在无盗窃基准卡与两类腐败对比卡中算出
- `2|b|a|d`: 设定没有显示式；三种供给结构在联合垄断目标 Π 的解读卡与三种结构排序卡中读出
- `2|b|a|d|a`: 假设 2 没有显示式；互补性与独立机构删去交叉项在式 (1) 与独立垄断两张解读卡中说明
- `4|b|a`: 设定没有显示式；三种结构下的税收类比在 4|b 的直觉卡与保密机制解读卡中说明

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `2|b|a|2|a|b`: the card gave MR_1 + (MR_2 - MC_2) dx_2/dx_1 = MC_1 as the one complete first-order condition, beside sibling cards that derive the coefficient (p_2 - MC_2), and did not name the different frameworks. It now says that (MR_2 - MC_2) holds when quantities are the choice variables and the paper's MR_2 notation is kept, that fixing p_2 and varying p_1 (the derivation in `2|b|a|2|a|a`) gives (p_2 - MC_2), that both contain the cost term that Eq. (1) omits, and that the sign condition is MR_2 > MC_2 or p_2 > MC_2 respectively. Eq. (1) of the paper (Section III, sections/s03.md) writes MR_1 + MR_2 dx_2/dx_1 = MC_1; the cards already attribute that form to the paper.
