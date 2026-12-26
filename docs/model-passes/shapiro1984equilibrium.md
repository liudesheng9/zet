# Post-Digest Model Passes Report: `shapiro1984equilibrium`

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
- Source divisions (`D:\zt-digest\shapiro1984equilibrium\book.zh.md`): 引言 (untitled); I. 基本模型 (A 工人, B 工人的努力决策, C 雇主, D 市场均衡, E 简单比较静态分析, F 福利分析); II. 拓展 (A 内生监督, B 风险厌恶, C 内生流动); III. 执行纪律约束的替代方法 (A 履约保证金, B 解雇的其他成本, C 异质工人); IV. 结论; References.
- Digest shape found: two groups. Group 1 held 引言, §I and §II as one Direct chain `1|c` … `1|c|15`, the Model Card `1|d` and the structure Card `1|e`. Group 2 held §III and §IV as one chain `2|a` … `2|a|8`.

Final top line (Card count of each top Card's own branch):

| # | Card | Cards |
|---|---|---|
| 1 | 不完全监督与充分就业不相容，均衡失业内生出解雇惩罚 (引言 note; structure Card `1|c`) | 5 |
| 2 | I. 基本模型：不偷懒条件与劳动需求的交点决定均衡失业，自然失业率过高 | 56 |
| 3 | II. 拓展：内生监督、风险厌恶与内生流动下均衡一般仍非最优 | 4 |
| 4 | III. 执行纪律约束的替代方法：保证金、声誉、转换成本与污名都不能完全取代均衡失业 | 12 |
| 5 | 结论：监控成本下的自然失业率并非最优，政府干预可促成帕累托改进 (§IV) | 3 |
| 6 | 术语表 | 44 |
| 7 | 参考文献 | 16 |

- Crossers and how they were settled: group 1 (引言 + §I + §II) → the 引言 note `1|c` went to the top line with its chain (`1|c|1`, `1|c|2`) and the literature note as Side branches; the old group Card became the §I lead with the six subsection notes A–F as Side branches (D keeps its three-note chain, B and F their two-note chains); the §II.A note went to the top line as the head of §II with §II.B and §II.C beside it. Group 2 (§III + §IV) → the old group Card became the §III lead with the §III opening note and subsections A (three-note chain), B, C (two-note chain) as Side branches; the §IV conclusion note went to the top line with the second conclusion note and footnote 22 as Side branches.
- Model Card (address, depth after the move): `Shapiro–Stiglitz 偷懒效率工资模型` (45, formal) `1|d` → `2|a` (first Side of the §I lead, where the model starts). Not edited.
- Leads: `rewrite` of the two group Cards into `2` (§I) and `4` (§III); one `demote` at `3`: a new §II summary takes the place of the §II.A note, which with §II.B and §II.C became its Side branches (+1 Card). The 引言 and §IV have no subsections and keep their notes as heads. The root index and the structure Card `1|c` were rewritten to the new top line.
- Sentences a move made false: none outside the rewritten Cards.
- Source corrections: none (the §II.A note already flags the source's misprint "employees" for employers).
- Gates: `check.mjs` → only `140 Cards before, 141 now` (the demote); `zt-check --tree shapiro1984equilibrium` → `no fault`; `term-link -Step relink` → cards_changed 0, complete true, cards_refused 0; `-PlanOnly` → cards_changed 0, complete true, cards_refused 0.

**Cited Links (2026-12-26).** The 另见 Links now point at the Card that holds the cited passage (map: `D:/zt-digest/_post/econ40/cited/shapiro1984equilibrium/map.json`; line numbers of the bilingual source file named in `cited/plan.json`). 20 place lines in 10 Cited Cards retargeted (12 to the 引言 literature note `1|a`, 8 to the scope note `1|b|1`), 0 kept, 0 without a line number. 8 place lines in 4 Cited Cards had no 另见 Link and got one (footnotes 19, 20, 22 to their footnote Cards `4|b|1|a`, `4|d|a`, `5|a`; §III.C to `4|d|1`). Gates: term-link relink then -PlanOnly cards_changed 0, complete true, cards_refused 0; zt-check --tree no fault.

## Post-digest Stage 2: illustrate (2026-12-26)

- Backup: `D:\zt\backups\zt-before-econ40-illustrate-20261226.sqlite3` (taken by the main session). Writes under `lockrun.mjs` (tag ill-G1).
- Head (formal, read with `get_model` after Stage 1): `shapiro1984equilibrium/2|a` (45 Cards).
- Module: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\shapiro1984equilibrium-2_a.mjs`.
- 9 figures. Model Card in three parts (five-stage timing with the worker's and the firm's problems; causal graph e, q, b, r, F → a, V_u → ŵ → F'(L) = ŵ → E, N − L*, with the feedback from L to a; a formal plot of the aggregate NSC (11) and labour demand with sliders b and q, the moving point E marked L*, w* on both axes, a dashed baseline curve and a read-out of the unemployment rate). The paper gives no numbers: axes are 示意 with named ticks (e, N, L*, w*); the curves use (11) with w̄ = 0, e = 1, r = 0.05, N = 1 and F(L) = 6L^0.6, stated in the figure. Setting figures: `|a` (state flows b, b + q, a), `|a|b` (U = w − e and the discount weight exp(−rt), slider r), `|a|b|a` (kept features against excluded channels), `|a|c` (asset equations (1) and (2) side by side), `|a|c|a` (probability of not yet being caught exp(−qt), slider q), `|a|d` (labour demand F'(L) = ŵ, slider ŵ), `|a|d|a` (F'(N) > e), `|a|e` (flow balance and a = bL/(N − L), slider b).
- The three digest artifact images (图 2, 3, 4) in the Model Card and chapter Cards are pictures, not charts, and were left alone.
- 直觉: all 8 owned 设定/假设 Cards already had a correct three-line 直觉; all kept. No 解读 card written.
- A first write of `|a|b|a` named V_u in the caption, which check-settings reported (`first`: V_u is first met in H|a|c); the caption was reworded and rewritten.
- Gates: `zt-check --model shapiro1984equilibrium/2|a --charts` → 9 charts in 45 Cards, 0 lint faults, 0 without a figure, 0 without a full 直觉. `verify.mjs --model` → 0 lint faults, 0 render failures. `qa-box.mjs --key shapiro1984equilibrium` → 0/9 charts faulty. `term-link -Step relink` then `-PlanOnly` → cards_changed 0, complete true, cards_refused 0. `check-settings.mjs` → `settings: all in the setting part, as a dependency tree`. A second dry run prints `same` for every Card.

## Claude's explanation cards (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-explain-20261226.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|a` | formal | `2\|a\|c` | 9 | 10 |

20 cards in all. Gate: `explain-model.mjs check` 1 models, 20 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.
