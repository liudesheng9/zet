# Post-Digest Model Passes Report: `banerjee1992simple`

- Owner: Xingtong Chen
- Generated: 2026-12-25 11:29 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=False |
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
- Source divisions (`D:\zt-digest\banerjee1992simple\book.zh.md`): 摘要; I. 引言; II. 基本模型; III. 均衡决策规则; IV. 结果讨论 (A 均衡的描述, B 福利性质); V. 扩展与修正 (A 替代性收益结构, B 替代性信息结构, C 选择顺序的内生化); VI. 结论; References.
- Digest shape found: three groups. Group 1 = 摘要 + §I–§III (one chain `1|c` … `1|c|11`, the Model Card `1|d`, the structure Card `1|e`); group 2 = §IV.A–B + §V.A (chain `2|a` … `2|a|9`, Model Card `2|b`); group 3 = §V.B–C + §VI (chain `3|a` … `3|a|6`).

Final top line (Card count of each top Card's own branch):

| # | Card | Cards |
|---|---|---|
| 1 | I. 引言：理性决策者观察前人选择而放弃自身信息，产生羊群行为与无效率 (old group 1 Card, with the abstract; structure Card `1|e`) | 9 |
| 2 | 基本模型：效用函数、资产收益与信号结构 (§II note) | 43 |
| 3 | 第一与第二位决策者的均衡选择 (§III note) | 6 |
| 4 | IV. 结果讨论：均衡以广泛的羊群行为为特征，且不是受约束的帕累托最优 (old group 2 Card) | 14 |
| 5 | V. 扩展与修正：改变收益结构、信息结构与行动顺序后羊群行为大体仍在 (old group 3 Card) | 8 |
| 6 | 结论评述：免费信号假设偏离现实但放宽后可能加剧羊群问题 (§VI note) | 6 |
| 7 | 术语表 | 43 |
| 8 | 参考文献 | 12 |

- Crossers and how they were settled: group 1 → the old group Card became the §I Card with the abstract-and-引言 chain beside it; the first §II note and the first §III note went to the top line as heads, each with the rest of its section's chain as a Side branch. Group 2 → the old group Card became the §IV lead with §IV.A (`4|a`, four-note chain) and §IV.B (`4|c`, three-note chain) as Side branches; the §V.A chain moved to the §V lead. Group 3 → the old group Card became the §V lead with §V.A, §V.B, §V.C; the first §VI note went to the top line with the other five §VI notes as its Side chain. The two §II footnote, §IV.B and §V.C footnote Cards moved with their notes.
- Model Cards (address, depth after the move): `序贯决策羊群行为模型（基本均衡、福利分析与扩展）` (39, formal; spans §II–§V) `1|d` → `2|b` (Side of the §II head, where it starts); `修改版正态学习对照模型（二次损失均值估计）` (5, concept) `2|b` → `4|a|2|a` (beside the §IV.A note on the normal learning model). None was edited.
- Leads: `rewrite` of the three group Cards into `1` (§I with the abstract), `4` (§IV) and `5` (§V). §II, §III and §VI have no subsections and keep their first note as head; no demote (+0 Cards). The root index and the structure Card `1|e` were rewritten to the new top line.
- Sentences a move made false: none outside the rewritten Cards.
- Source corrections: none (the digest already flags the translation's "超过 $k^*$ 人" in proposition 1 and the $N(1-\epsilon)$ limit in §IV.B).
- Gates: `check.mjs` → `no fault` (142 Cards before and after); `zt-check --tree banerjee1992simple` → `no fault`; `term-link -Step relink` → cards_changed 0, complete true, cards_refused 0; `-PlanOnly` → cards_changed 0, complete true, cards_refused 0.

**Cited Links (2026-12-26).** The 另见 Links now point at the Card that holds the cited passage (map: `D:/zt-digest/_post/econ40/cited/banerjee1992simple/map.json`; line numbers of the bilingual source file named in `cited/plan.json`). 24 place lines in 10 Cited Cards retargeted from the old group Card to the 引言 notes (`1|c|1` with footnotes 1–4, `1|c|2|a`, `1|c|2|b` with footnote 9, `1|c|3`), 0 kept, 0 without a line number. No place line lacked a 另见 Link (addlink plan: 0 lines). Gates: term-link relink then -PlanOnly cards_changed 0, complete true, cards_refused 0; zt-check --tree no fault.

## Post-digest Stage 2: illustrate (2026-12-26)

- Backup: `D:\zt\backups\zt-before-econ40-illustrate-20261226.sqlite3`.
- Head: `banerjee1992simple/2|b` (formal Model Card, the sequential herding model).
- Module: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\banerjee1992simple-2_b.mjs`.
- Figures: 6. The Model Card has three parts: order of moves with each agent's problem and the forward solution, causal structure with the history feedback, comparative statics. The settings `|a`, `|a|f` and the assumptions `|a|b`, `|a|c`, `|a|d` have one figure each. The formal axis charts are Π(α, β) = (1−α)(1−β)/[1−α(1−β)] against β with α and β sliders (the paper's check point is α = β = 0.5 and Π = 1/3), prob[X ≥ 2] under rule D* against n with the dashed 1 − Π bound, and the payoff bars of the first-prize setting (named ticks z1, z2).
- 直觉: the existing digest sections were kept (right and complete), including the 定义 part `|a|3|a`. No new section was written.
- Gates: `zt-check --model --charts` 6 charts, 0 lint faults, 0 Cards without a figure, 0 without a full 直觉; `verify.mjs --model` 0 lint faults, 0 render failures; `qa-box.mjs --key` 0/6 charts faulty; term-link relink and `-PlanOnly` complete true, cards_changed 0, cards_refused 0; `check-settings.mjs` all in the setting part (pre-existing advice lines only). A rerun of the module prints `same` for every Card.

## Claude's explanation cards (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-explain-20261226.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|b` | formal | `2\|b\|c` | 4 | 9 |
| `4\|a\|2\|a` | concept | `4\|a\|2\|a\|b` | 0 | 1 |

16 cards in all. Gate: `explain-model.mjs check` 2 models, 16 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.
