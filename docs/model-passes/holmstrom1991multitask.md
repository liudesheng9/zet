# Post-Digest Model Passes Report: `holmstrom1991multitask`

- Owner: Xingtong Chen
- Generated: 2026-12-30 08:05 UTC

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

## Post-digest Stage 1: literature organize (2026-12-30)

Backup: `D:\zt\backups\zt-before-econ23-organize-20261230.sqlite3` (taken by the main session). Scratch: `D:\zt-digest\_post\econ23\holmstrom1991multitask\`.

**Source divisions** (`book.zh.md`): §1 引言; §2 线性委托—代理模型 (§2.1, §2.2, §2.3); §3 努力与注意力的分配激励 (§3.1, §3.2, §3.3); §4 对外部活动的限制 (no subsections; the heading `回报` is the axis label of Figure 1, not a division); §5 在两名代理人之间分配任务 (preamble, §5.1, §5.2); §6 结论. No abstract, no appendix.

**Final top line** (Cards per branch): 1 §1 引言 (22, with the structure Card `1|e`) · 2 §2 线性委托—代理模型 (44) · 3 §3 努力与注意力的分配激励 (12) · 4 §4 对外部活动的限制 (27) · 5 §5 在两名代理人之间分配任务 (30) · 6 §6 结论 (1) · 7 术语表 (78) · 8 参考文献 (33). 246 Cards before, 248 after (two demotes).

**Crossers and how they were settled.**
- Group 1 held §1 and §2 in one chain (`1|c` … `1|c|20`). The §1 notes stay under Card 1; the §2.1 chain, the §2.2 Card and the §2.3 chain went under a new §2 summary (demote of the §2.1 head), with the linear model (`2|a`) as its first Side branch.
- Group 2 held §3 and the first half of §4 in one chain. It was split into §3.1, §3.2, §3.3 Side branches of Card 3; the §4 notes went under a new §4 summary (demote of the §4 head) with the outside-activity model (`4|a`).
- Group 3 held the end of §4 (责任原则 to 排他性), §5 and §6. The §4 Cards joined the §4 chain after 命题 3; Card 3 (most content §5) became the §5 lead; the §6 Card went to the top line as Card 6.

**Model Cards after the move** (none edited): `holmstrom1991multitask/2|a` linear multitask model (level 2, formal, under §2); `holmstrom1991multitask/4|a` outside-activity restriction model (level 2, under §4); `holmstrom1991multitask/5|b` two-agent task grouping model (level 2, under §5).

**Leads.** demote: §2 (`2`, old head `2|b`), §4 (`4`, old head `4|b`). rewrite: §1 (`1`), §3 (`3`), §5 (`5`), the structure Card `1|e`, the root index. Retitle only: §6 (`6`, `6. 结论：激励问题须把多种工具放在一起整体分析`).

**Source corrections.** `4|b|6|a` (footnote 15): source line `§5 脚注15` corrected to `§4 脚注15` (the marker sits in §4 after 命题 4; only the footnote text is printed on the page where §5 starts).

**Gates.** `check.mjs`: top line as above, "246 Cards before, 248 now", no structural fault, no broken Link. `zt-check --tree holmstrom1991multitask`: no fault. `term-link -Step relink`, then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2026-12-30).** The `第 n 行` numbers count lines of the bilingual source file (scholar file 8645), not `book.zh.md`. `map.json` has 17 entries (footnote 15 maps back to the §4 chain). 92 place lines in 31 Cited Cards retargeted from top-line Cards to the section, subsection or chain-head Card (51 → `1|c`, 16 → `3|c`, 11 → `4|b`, 4 → `2|b`, 4 → `5|c`, 2 each → `2|c`, `3|b`, `5|d`), 0 kept, 0 without a line number. 2 place lines without any 另见 Link (`8|r`, §6) got ` 另见 [[holmstrom1991multitask/6]]`. Relink after: `cards_changed` 0, `complete` true, `cards_refused` 0; `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate (2026-12-30)

Backup: `D:\zt\backups\zt-before-econ23-illustrate-20261230.sqlite3` (taken by the main session). Skill: `zt-model-illustrate`, every render through `D:\zt-digest\_post\econ23\renderrun.mjs`, every write through `lockrun.mjs`.

**Heads and module files** (in `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\`):
- `holmstrom1991multitask/2|a` (linear multitask model, §2–3): `holmstrom1991multitask-2_a.mjs`. 8 figures: Model Card (three parts: order of moves and solution order; causal graph r, Σ, C, B → α → risk premium and effort reaction → joint surplus; the independent baseline $\alpha_i/B_i=1/(1+rC_{ii}\sigma_i^2)$ computed against $r\sigma_i^2$ with a $C_{ii}$ slider, and four change panels), `|a` (effort, signal, linear pay, CE), `|a|b` (three 示意 shape plots: C convex, B concave, μ concave; B ≠ x), `|a|c` (contingent actions aggregated by λ_i), `|a|d` (cost of total attention with the no-aversion zone below $\bar t$, 示意), `|a|d|a` (the two two-activity settings, §3.2 and §3.3), and the two digest charts rebuilt with the kit: `|a|2|b|a` (formula (7), α₁ against C₁₂ with B₁ and rσ₁² sliders, example parameters stated) and `|a|4|b|a` (employment π¹² against contracting M − ½rσ_ν², exact slope −½, switch point 2(M − π¹²)).
- `holmstrom1991multitask/4|a` (outside activities, §4): `holmstrom1991multitask-4_a.mjs`. 3 figures: Model Card (order of moves and the two-stage solution; causal graph; Proposition 3 rule (12) drawn as the paper's figure 1 with an α slider, example $v_k=a_kt-t^2/2$, p = 1, crossings $\hat t_k$ as named ticks; Proposition 4(i) $\alpha/p=1/[1+r\sigma^2/(dt/d\alpha)]$ against rσ² with a dt/dα slider), `|a` (pool K with excluded tasks; net cost (8)), `|a|b` (concave $v_k$, linear $B=pt$, exclusion rather than quotas; 示意).
- `holmstrom1991multitask/5|b` (task grouping, §5): `holmstrom1991multitask-5_b.mjs`. 5 figures: Model Card (order of moves and chapters 1–3; causal graph σ²(k), μ′, t(k), workloads → ϱ(k), standardized commission (24) → risk cost → cost (14); Proposition 6 corollary computed for σ²(k) = 0.1 + 3k, t(k) = 1, μ′ = 1, C = t²/2 with a $\bar t_1$ slider and the standardized commissions as read-outs), `|a` (two agents' attention over k, 示意; (13) and C), `|a|b` (independent normal signals; small tasks), and the two digest charts rebuilt: `|a|2|b|a` (threshold (23) on the ϱ(k) line) and `|a|3|a|a` (V(ε) for the same example, V′(0) = −0.375r drawn as the tangent, r slider).

**直觉.** All owned 设定/假设 Cards and the 定义 parts (`2|a|a|4|a`, `5|b|a|2|c`) already had a right and complete **直觉** from the digest: kept, none written (16 figures, 0 new 直觉).

**Gates.** `preview.mjs`: 0 faults on each module (all PNGs inspected). `zt-check --model <head> --charts`: 2|a 8 charts in 28 Cards, 4|a 3 in 15, 5|b 5 in 17; each 0 lint faults, 0 Cards without a figure, 0 without a full 直觉. `verify.mjs --model <head>`: 0 lint faults, 0 render failures, 0 missing, light and dark, for all three. `qa-box.mjs --key holmstrom1991multitask`: 0/16 charts faulty. `term-link -Step relink` then `-PlanOnly`: cards_changed 0, complete true, cards_refused 0. `check-settings.mjs`: "settings: all in the setting part, as a dependency tree" for all three heads (advice lines only, in text the pass did not touch).

## Claude's explanation cards (2026-12-30)

Backup: `D:\zt\backups\zt-before-econ23-explain-20261230.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|a` | formal | `2\|a\|c` | 6 | 3 |
| `4\|a` | formal | `4\|a\|c` | 5 | 0 |
| `5\|b` | formal | `5\|b\|c` | 6 | 2 |

25 cards in all. Gate: `explain-model.mjs check` 3 models, 25 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

## Final term-link convergence (2026-12-30)

After all three stages and the corrections, `zt-digest term-link -Step relink -CitationKey holmstrom1991multitask` then `-PlanOnly`: `ok  holmstrom1991multitask changed 19 added 48 repaired 0 refused 0 | plan 0 true` (plan: cards_changed, complete). `zt-check --tree`, settings, network, model and chart checks are the same as before the explanation pass.
