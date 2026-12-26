# Post-Digest Model Passes Report: `myerson1981optimal`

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
- Source divisions (`D:\zt-digest\myerson1981optimal\book.zh.md`; the sections are run-in headings, none has subsections): 摘要; 1. 引言; 2. 基本定义与假设; 3. 可行拍卖机制; 4. 问题分析; 5. 正则情形下的最优拍卖; 6. 一般情形下的最优拍卖; 7. 独立性假设; 8. 实施; References.
- Digest shape found: the whole paper in one group (`1`), its notes one Direct chain `1|c` … `1|c|14` (§1–§8), two Model Cards `1|d`, `1|e` and the structure Card `1|f` at the end of the group.

Final top line (Card count of each top Card's own branch):

| # | Card | Cards |
|---|---|---|
| 1 | 1. 引言：卖方在不完全信息下设计拍卖，最优拍卖可能低价出售或不卖给最高出价者 (old group Card; structure Card `1|f`) | 4 |
| 2 | §2 基本设定：独立价值估计分布与公开卖方估值 | 43 |
| 3 | §3 直接显示机制与风险中性期望效用 | 3 |
| 4 | §4 条件获胜概率与可行拍卖机制的简化刻画（引理 2） | 3 |
| 5 | §5 正则性条件与正则情形下的最优分配规则 | 4 |
| 6 | §6 一般情形的构造：分位数变换、凸包与优先级水平 | 3 |
| 7 | §7 非独立估值离散算例：边际赌局榨取全部价值 | 19 |
| 8 | §8 实施问题：计算可行性、敏感性分析与模型局限 | 1 |
| 9 | 术语表 | 41 |
| 10 | 参考文献 | 15 |

- Crossers and how they were settled: the one group held all eight sections. The 引言 note `1|c` (with the literature note `1|c|a`) and the structure Card stayed under the old group Card, which became the §1 Card. For §2–§8 the first note of each section went to the top line as the section's head, and the rest of the section's chain became its Side branches (§4: `4|a` → `4|a|1` stays a chain; §3 likewise).
- Model Cards (address, depth after the move): `独立估值下的单物品最优拍卖设计模型` (41, formal; spans §2–§6) `1|d` → `2|b` (Side of the §2 head, where the model starts); `非独立估值下的离散拍卖与非负支付线性规划模型` (16, formal) `1|e` → `7|c` (Side of the §7 head). None was edited.
- Leads: `rewrite` of the old group Card `1` into the §1 Card (it held only a whole-paper digest summary; its facts now stand in the §1 Card, the root index and the structure Card). §2–§8 have no subsections, so they keep their first note as head with its own title. The root index and the structure Card `1|f` were rewritten to the new top line.
- Sentences a move made false: none found (no "本组/第 N 组" wording outside the rewritten Cards).
- Source corrections: none.
- Gates: `check.mjs` → `no fault` (137 Cards before and after); `zt-check --tree myerson1981optimal` → `no fault`; `term-link -Step relink` → cards_changed 0, complete true, cards_refused 0; `-PlanOnly` → cards_changed 0, complete true, cards_refused 0.

**Cited Links (2026-12-26).** The 另见 Links of the Cited list now point at the Card that holds the cited passage (map: `D:/zt-digest/_post/econ40/cited/myerson1981optimal/map.json`; the line numbers are those of the bilingual source file named in `cited/plan.json`). 30 place lines in 13 Cited Cards retargeted (24 to the literature note `1|c|a`, 2 each to `4|a|1`, `5|a`, `6`), 0 kept, 0 without a line number; no place line lacked a 另见 Link (addlink plan: 0 lines). Gates: term-link relink then -PlanOnly cards_changed 0, complete true, cards_refused 0; zt-check --tree no fault.

## Post-digest Stage 2: illustrate (2026-12-26)

- Backup: `D:\zt\backups\zt-before-econ40-illustrate-20261226.sqlite3` (taken by the main session). Writes under `lockrun.mjs` (tag ill-G1).
- Heads (formal, read with `get_model` after Stage 1): `myerson1981optimal/2|b` (41 Cards), `myerson1981optimal/7|c` (16 Cards).
- Modules: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\myerson1981optimal-2_b.mjs`, `...\modules\myerson1981optimal-7_c.mjs`.
- `2|b`: 8 figures. Model Card in three parts (sequence of moves and the two players' problems; causal graph f_i, e_i, t_0 → c_i / c̄_i → p → x → U_0, U_i(a_i); a formal axis plot of the seller's revenue against the reserve price in the paper's symmetric U[0,100] example, slider n, peak at 50, n = 1 gives 25, plus panels of the four comparisons). Setting figures: `|a` (supports and public t_0, who knows what), `|a|b` (independent draws, common prior), `|a|c` (revision effects (2.7)–(2.8)), `|a|d` (regularity: regular against non-regular c_i, 示意), `|a|e` (direct mechanism (p,x) to (3.1)–(3.2)). Two digest axis charts rebuilt with the kit: `|a|2|b|b` (asymmetric uniform bidders, boundary 2t_i − b_i = 2t_j − b_j, named ticks only) and `|a|3|a` (ironing: H_i and its hull G_i, h_i and g_i, computed for a stated 示意 piecewise density; hull flat on [q_1, q_2]).
- `7|c`: 3 figures. Model Card (sequence; causal graph of the marginal bet; bars of U_0 = 70, 70, 66⅔ from §7). `|a`: joint distribution table and conditional-probability bars (1/3, 2/3). `|a|b`: risk-neutral utility against a concave one (示意) and the range of payments (x_i < 0 allowed, then x_i ≥ 0).
- 直觉: every owned 设定/假设/定义 Card already had a correct three-line 直觉 from the digest; all were kept (2|b: 5 setting Cards and 3 定义 parts; 7|c: 2 setting Cards). No 解读 card written.
- Gates: `zt-check --model … --charts` → 2|b: 8 charts in 41 Cards, 0 lint faults, 0 without a figure, 0 without a full 直觉; 7|c: 3 charts in 16 Cards, 0/0/0. `verify.mjs --model` → both 0 lint faults, 0 render failures, light and dark. `qa-box.mjs --key myerson1981optimal` → 0/11 charts faulty. `term-link -Step relink` then `-PlanOnly` → cards_changed 0, complete true, cards_refused 0. `check-settings.mjs` → both `settings: all in the setting part` (advice lines only, unchanged). A second dry run of both modules prints `same` for every Card.
