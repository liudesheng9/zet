# Post-Digest Model Passes Report: `glaeser1992growth`

- Owner: Xingtong Chen
- Generated: 2026-12-26 08:29 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=1 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 13 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-26)

- Backup: `D:\zt\backups\zt-before-econ40-organize-20261226.sqlite3` (taken by the main session before the stage).
- Source divisions (`D:\zt-digest\glaeser1992growth\book.zh.md`): I. 引言 (with 标题页 and 摘要); II. 动态外部性理论; III. 数据 (数据集的构建, 数据描述); IV. 各城市行业增长的结果; V. 静态外部经济：地方化与城市化 (地方化, 城市化); VI. 结论. No appendix.
- Digest shape found: two groups. Group 1 held §I–§III in one chain with the theory Model Card `1|d`; group 2 held §IV–§VI in one chain, three Model Cards `2|b`–`2|d` and 19 Findings `2|e`–`2|w` appended at its end.

Final top line (Card count of each top Card's own branch):

| # | Card | Cards |
|---|---|---|
| 1 | I. 引言：用城市—行业的增长检验三种动态外部性理论 (structure Card `1|e`) | 12 |
| 2 | 动态外部性理论在溢出源泉与本地竞争两维度上分歧 (§II, with the theory model) | 21 |
| 3 | III. 数据：由 1956 与 1987 年《县域商业格局》构建 170 个城市的 1,016 个城市—行业 | 51 |
| 4 | IV. 各城市行业增长的结果：专业化抑制增长，本地竞争与城市多样性促进增长 | 33 |
| 5 | V. 静态外部经济：自然优势与地方化外部性解释专业化，表 5 支持总需求溢出 | 23 |
| 6 | 结论：成熟城市证据更符合 Jacobs-Rosenberg-Bairoch 模型 (§VI) | 2 |
| 7 | 术语表 | 49 |
| 8 | 参考文献 | 29 |

- Crossers and how they were settled: group 1 → its Card kept §I; the §II chain (`1|c|4`–`1|c|8`) and the §III chain (`1|c|9`–`1|c|12`) went to the top line under their first notes. Group 2 → its Card kept §IV (the largest part); the §V chain and the §VI chain went to the top line; in §V the 城市化 notes became a second subsection. The Findings went beside the notes that report them: Table 2 means beside `4|a`, `4|a|2`, `4|a|3`; the city-level result beside footnote 6 (`4|a|a`); Table 3 controls beside `4|a|5`; Table 3 externality results beside `4|a|6`; the no-mining check beside `4|a|7`; Table 4 beside `4|a|9`; Table 5 (0.458%) beside `5|b|1`.
- Model Cards (address, level, size after the move), none edited: `城市—行业就业增长与动态外部性理论模型` (formal, 15) `1|d` → `2|b`, under §II, where its setting (eq. 1–7) is; `美国城市—行业就业与工资增长的动态外部性实证检验` (empirical, 45) `2|b` → `3|c`, under §III, where its data part starts (sections/s03); `静态外部经济框架：地方化与城市化外部性` (concept, 5) `2|c` → `1|f`, under §I, where it starts (sections/s01.md:65-71, before its §V part); `城市层面总需求溢出与拥挤效应实证检验（表 5）` (empirical, 17) `2|d` → `5|b|a`, Side of the §V 城市化 head. Calls that could go the other way: the empirical model could sit under §IV, where its results are, and the static framework under §V, whose title it carries; the brief's rule (file it where it starts) decided both.
- Leads: `rewrite` of the group Cards into `1` (§I) and `4` (§IV); `demote` at §III (new summary `3`, the 数据集的构建 chain head became `3|a`, 数据描述 `3|b`, the model `3|c`) and at §V (new summary `5`, 地方化 head `5|a`, 城市化 head `5|b`), +2 Cards. The root index and the structure Card `1|e` were rewritten to the new top line.
- Sentences a move made false, corrected: the source line of the Table 5 Finding `5|b|1|a` linked the old group Card (now the §IV lead) with "§V"; it now cites `[[glaeser1992growth]] §V`. The §IV Findings' source lines link `glaeser1992growth/4`, which is still the §IV lead, and were kept.
- Source corrections: none.
- Gates: `check.mjs` → top line as above, `219 Cards before, 221 now` (the two demotes), no other fault; `zt-check --tree glaeser1992growth` → `no fault`; `term-link -Step relink` → cards_changed 0, complete true, cards_refused 0; `-PlanOnly` → cards_changed 0, complete true, cards_refused 0.

**Cited Links (2026-12-26).** The 另见 Links of the Cited list now point at the section or subsection Card that holds the cited passage (map: `D:/zt-digest/_post/econ40/cited/glaeser1992growth/map.json`; line numbers are those of the bilingual source file named in the Cited plan). 20 place lines in 7 Cited Cards retargeted (§II passages from the old group Card to `2`), 70 already right, 0 kept as deeper Links, 0 without a line number. 38 place lines in 13 Cards had no 另见 Link and got one (`addlink.mjs`: 钢铁业案例 → `3|b|a` 2, 地方化 → `5|a` 14, 城市化 → `5|b` 16, 结论 → `6` 6). Term Cards carry no such Links. Gates: term-link relink then -PlanOnly cards_changed 0, complete true, cards_refused 0; zt-check --tree no fault.

## Post-digest Stage 2: illustrate (2026-12-26)

- Backup: `D:\zt\backups\zt-before-econ40-illustrate-20261226.sqlite3` (made by the main session).
- Head: `glaeser1992growth/2|b` (formal). Module: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\glaeser1992growth-2_b.mjs`.
- Figures: 6 (Model Card in three parts; setting `|a`, `|a|b`, assumptions `|a|c`, `|a|b|a`; the digest's hand-drawn 2×2 matrix in `|a|1|a|a` rebuilt with the kit's table, same cells). Formal axis charts: equation (7) solved for employment growth with an α slider (wage and national terms set to 0, 示意), and f(l) = l^(1−α) with f′(l) on numeric axes.
- 直觉: none written; the digest's sections on all four setting cards were read and kept.
- Gates: `zt-check --model glaeser1992growth/2|b --charts` → 6 charts, 0 lint faults, 0 Cards without a figure, 0 without a full 直觉; `verify.mjs` → 0 lint, 0 render failures; `qa-box.mjs --key glaeser1992growth` → 0/7 charts faulty; `check-settings.mjs` → settings all in the setting part; `term-link -Step relink` → cards_changed 0, complete true, cards_refused 0, then `-PlanOnly` → cards_changed 0, complete true, cards_refused 0.

**Digest charts redrawn with the kit (2026-12-26).** The hand-made digest chart of `glaeser1992growth/1|f|a|1` (HTML-wrapped svg, flagged `svg-only` and other lint or geometry faults in `qa/bad.txt`) was rebuilt with the chart kit of zt-model-illustrate (module `D:\zt-digest\_post\econ40\redraw-R2\mods\glaeser1992growth.mjs`, previewed with 0 faults in light and dark) and written under the econ40 write lock (tag `redraw-R2`). Only the ```chart fence changed in each Card. The four-mechanism comparison is now a kit table. Gates: `qa-box.mjs --key glaeser1992growth`: 7 charts, 0 faults, every redrawn Card a kit chart with no lint. `term-link -Step relink` and `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0. `zt-check --tree glaeser1992growth`: "no fault".

## Claude's explanation cards (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-explain-20261226.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `1\|f` | concept | `1\|f\|b` | 0 | 1 |
| `2\|b` | formal | `2\|b\|c` | 5 | 1 |
| `3\|c` | empirical | `3\|c\|d` | 1 | 4 |
| `5\|b\|a` | empirical | `5\|b\|a\|c` | 1 | 2 |

19 cards in all. Gate: `explain-model.mjs check` 4 models, 19 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Left as it is:** `5|b|a|a|4|b|a` (notgiven list): its 未报告 refers to a comparison regression without 1956 wages, not to a standard error; Table 5 gives .458 (.033) and the card says so.
- **Left as it is:** scan2 entry `3|c|a|5|b` (.00053, .0007, ratio 0.76): the card says the effect is not significant, which agrees with Table 4; the other entries are standard errors (Table notes: standard errors in parentheses).
