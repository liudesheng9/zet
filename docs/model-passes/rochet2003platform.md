# Post-Digest Model Passes Report: `rochet2003platform`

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
- Source divisions (`D:\zt-digest\rochet2003platform\book.zh.md`): 摘要; 1 引言; 2 垄断平台基准模型 (2.1 私人垄断, 2.2 拉姆齐定价); 3 竞争平台 (3.1 建模, 3.2 非对称价格下的交易量, 3.3 专有平台之间的竞争, 3.4 联合机构之间的竞争); 4 商业模式的决定因素; 5 线性需求; 6 推广到固定用户费和使用成本; 7 总结与微型案例研究 (7.1–7.7); 8 关于双边市场的最终思考; References; 附录 (命题 5 的证明, 命题 6 的证明).
- Digest shape found: six groups that cut across the source sections. Group 1 = 摘要 + §1 + §2 preamble + §2.1 (chain `1|c` … `1|c|9`, main Model Card `1|d`, structure Card `1|e`); group 2 = §2.2 + §3.1 + §3.2; group 3 = §3.3 + §3.4 + §4; group 4 = §5 + §6 + §7 opening + §7.1 (with Model Card `4|b`); group 5 = §7.2–§7.7 + §8 (with Model Cards `5|b`, `5|c`); group 6 = 附录.

Final top line (Card count of each top Card's own branch):

| # | Card | Cards |
|---|---|---|
| 1 | 1 引言：双边市场的平台必须让两侧都参与，既要定价格水平，也要设计价格结构 (old group 1 Card, with the abstract; structure Card `1|e`) | 10 |
| 2 | 2 垄断平台基准模型 (old group 2 Card; preamble `2|b`, §2.1 `2|c`, §2.2 `2|d`) | 54 |
| 3 | 3 竞争平台 (old group 3 Card; §3.1 `3|a`, §3.2 `3|b`, §3.3 `3|c`, §3.4 `3|d`) | 24 |
| 4 | 三个外生参数刻画明星买方、被锁定买方与多归属变动 (§4 note) | 4 |
| 5 | 第 5 节用带外部选项的 Hotelling 模型参数化平台可替代性 (§5 note) | 3 |
| 6 | 6 推广到固定用户费和使用成本 (old group 4 Card) | 23 |
| 7 | 7 总结与微型案例研究 (old group 5 Card; opening `7|a`, §7.1 `7|b` … §7.7 `7|h`) | 23 |
| 8 | 8 双边市场的判据是平台能否有效交叉补贴 (§8 note) | 12 |
| 9 | 附录：命题 5 与命题 6 的形式证明 (old group 6 Card; proof of proposition 5 `9|a`, of proposition 6 `9|b`) | 10 |
| 10 | 术语表 | 96 |
| 11 | 参考文献 | 25 |

- Crossers and how they were settled: every group crossed source sections. §2 notes left group 1 for the §2 Card, §2.2 notes left group 2 for it too. The §3.1–§3.2 notes of group 2 and the §3.3–§3.4 notes of group 3 now sit under the §3 Card, one Side branch per subsection. The first §4, §5 and §8 notes went to the top line as heads with the rest of their chains. The §7 opening and §7.1 notes of group 4 moved under the §7 Card. The §7.1 footnote Card (`7|b|a`, footnotes 18–20 printed at the head of §7.2) went beside the §7.1 head. The proof of proposition 6 became its own Side branch of the 附录 Card. The References come before the 附录 in the source; the 附录 Card stays before the two reference lists, which the brief puts last.
- Model Cards (old → new address, depth after the move, kind): `双边平台按笔定价与竞争模型` (formal) `1|d` → `2|a` (depth 2, first Side of the §2 Card, where its set-up starts); `含固定用户费与使用成本的双边平台模型` (formal) `4|b` → `6|b` (depth 2, Side of the §6 Card); `互联网骨干网终端接续费与非营利平台类比模型` (concept) `5|b` → `7|c|b` (depth 3, beside the §7.2 head); `双边市场界定、中性判据与三种摩擦机制框架` (concept) `5|c` → `8|b` (depth 2, Side of the §8 head). None edited.
- Leads: `rewrite` of the six group Cards into `1` (引言 with the abstract), `2` (§2), `3` (§3), `6` (§6), `7` (§7) and `9` (附录). §4, §5 and §8 have no subsections and keep their first note as head; no demote (+0 Cards). The root index and the structure Card `1|e` were rewritten to the new top line.
- Sentences a move made false, corrected: `7|b|a` said footnotes 18–20 explain the §7.1 case "in [[…/6]]" (now §6) → `[[…/7|b]]`; `9|a` pointed proposition 5 at the old group Card `[[…/3]]` → `[[…/4|b]]`; `9|b` pointed proposition 6 at `[[…/6]]` → `[[…/5|a|1]]`.
- Source corrections: none.
- Gates: `check.mjs` → `no fault` (285 Cards before and after); `zt-check --tree rochet2003platform` → `no fault`; `term-link -Step relink` → cards_changed 0, complete true, cards_refused 0; `-PlanOnly` → cards_changed 0, complete true, cards_refused 0.

**Cited Links (2026-12-26).** The 另见 Links now point at the Card that holds the cited passage (map: `D:/zt-digest/_post/econ40/cited/rochet2003platform/map.json`; line numbers of the bilingual source file named in `cited/plan.json`). 60 place lines in 19 Cited Cards retargeted from the old group Cards to the notes and footnote Cards that hold the passage (引言 literature `1|c|5|a`; §2 `2|b|1`, `2|b|1|a`, `2|d|a`; §3 `3|a|a`, `3|d|a`, `3|d|1|a`; §7 `7|c`, `7|d`, `7|e|1`; §8 `8|a`, `8|a|3`, `8|a|5`), 0 kept, 0 without a line number. No place line lacked a 另见 Link (addlink plan: 0 lines). Gates: term-link relink then -PlanOnly cards_changed 0, complete true, cards_refused 0; zt-check --tree no fault.

## Post-digest Stage 2: illustrate (2026-12-26)

- Backup: `D:\zt\backups\zt-before-econ40-illustrate-20261226.sqlite3` (taken by the main session before the stage).
- Heads (formal): `rochet2003platform/2|a`, `rochet2003platform/6|b`.
- Modules: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\rochet2003platform-2_a.mjs`, `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\rochet2003platform-6_b.mjs`. The paper gives no numbers except the bound (1+√5)/2 of Proposition 6(iv). The `2|a` price plot is computed from (32) with Δ = 1, p₀ = 1, c = 1, T = p₀ + δ(Δ+δ)/2 and D^S = A − p^S under an A slider; the `|a|e|e` utilities are computed from the Hotelling setting with Δ = 1, δ = 0.6, p₀ = 0.3, p^B = 0.5 (crossings x₁, x₂, x₃); the `6|b` plot evaluates the Proposition 7 condition with the three elasticities as sliders. All marked 示意.
- Figures `2|a`: 10. Model Card (three parts: the order of pricing, joining and trading with steps, and the four governance problems; the causal structure from the benefit distributions, c, m and governance through the elasticities and σ, η_o^B to the price level, the price structure, the steering threshold, Q and profit or welfare; the comparative statics: p_P^B, p_P^S and their sum against δ/Δ with the golden-ratio bound, the Proposition 5 direction table, four chapter panels). `|a` the per-transaction platform and the buyer quasi-demand under a p^B slider. `|a|b` Q = D^B·D^S, a log-concave log D^B, the struck-out fixed fee, fixed usage cost and surcharge. `|a|c` (定义) V^k as the area under D^k right of p^k. `|a|e` single- against multi-homing sellers and inequality (10) on a number line. `|a|e|a` the (b₁^B, b₂^B) plane split into platform 1, platform 2 and no trade. `|a|e|b` p_i^B and p_i^S against the access charge a_i with their constant sum c + m (19). `|a|e|b|a` constant markups m^B, m^S and member profit = markup × volume. `|a|e|d` the three θ perturbations side by side. `|a|e|e` the four net-utility curves on the Hotelling line.
- Figures `6|b`: 4. Model Card (three parts: the order of fees, single-homing buyers, joining sellers and profit, with each side's problem; the causal structure with the N^B ↔ N^S feedback and the four elasticities into Proposition 7; the comparative statics: the buyer share p^B/(p^B+p^S) against η_N^S, the advertising case at η_N^S = 0, three chapter panels). `|a` the per-transaction markups and the buyer net utility. `|a|b` the struck-out multi-homing and the other three restrictions. `|a|c` (定义) the demand system (23)–(24) with the four elasticities on its arrows.
- 直觉: 0 written; the 12 digest-written 直觉 sections of the setting, assumption and 定义 cards (9 in `2|a`, 3 in `6|b`) were read and kept. The 判据 `2|a|a|d`, 均衡定义 `2|a|a|e|c` and `6|b|a|d` got no figure (optional).
- Fix during the pass: the first `2|a|a|b` figure wrote $p^k$ and the first `6|b|a` caption wrote $p_i^k$; check-settings reported `first` for $p$ in both models. The figures now name the side ($p^B$, $p_i^B$, $p_i^S$).
- Gates: `zt-check --model rochet2003platform/2|a --charts` → 10 chart(s) in 45 card(s); 0 lint fault(s); 0 card(s) without a figure; 0 card(s) without a full 直觉. `zt-check --model rochet2003platform/6|b --charts` → 4 chart(s) in 16 card(s); 0 lint fault(s); 0 card(s) without a figure; 0 card(s) without a full 直觉. `verify.mjs --model` → 0 lint fault(s); 0 render failure(s) for both (light and dark). `qa-box.mjs --key rochet2003platform` → 0/14 charts faulty. `check-settings.mjs` → settings: all in the setting part, as a dependency tree (both heads). `term-link -Step relink` → cards_changed 0, complete true, cards_refused 0; `-PlanOnly` → the same.

## Claude's explanation cards (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-explain-20261226.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|a` | formal | `2\|a\|c` | 14 | 1 |
| `6\|b` | formal | `6\|b\|c` | 6 | 0 |
| `7\|c\|b` | concept | `7\|c\|b\|b` | 0 | 1 |
| `8\|b` | concept | `8\|b\|b` | 0 | 1 |

27 cards in all. Gate: `explain-model.mjs check` 4 models, 27 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `2|a|a|b`: 假设 1 没有展示式，其内容（无固定费、独立匹配、对数凹）在直觉卡与准需求、命题 1 的解读卡中说明
- `2|a|a|e|a`: 假设 2 没有展示式，其内容（买方选平台、对称分布）在两种准需求与引导阈值的解读卡中说明
- `2|a|a|e|b|a`: 假设 3 没有展示式，恒定加价在接入费 (19) 与命题 4 的解读卡中说明
- `6|b|a|b`: 假设 1 没有展示式，买方单归属与对称均衡在直觉卡与利润式的解读卡中说明
- `7|c|b|a`: 设定卡只列骨干网与用户类型，没有展示式；机制卡另有解读卡
- `8|b|a`: 设定卡只给定性判据，没有展示式；判据在直觉卡与摩擦机制的解读卡中说明
