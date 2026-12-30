# Post-Digest Model Passes Report: `brunnermeier2009market`

- Owner: Xingtong Chen
- Generated: 2026-12-30 08:05 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `zero_move_hygiene` | reasons=['zero_move_hygiene'] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 0 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-30)

Backup: `D:\zt\backups\zt-before-econ23-organize-20261230.sqlite3`. Scratch: `D:\zt-digest\_post\econ23\brunnermeier2009market\`.

**Source divisions** (`book.zh.md`): 摘要 and 引言 (unheaded), 1. 模型, 2. 保证金设定与流动性（时刻 1）, 3. 脆弱性与流动性螺旋（时刻 1）(3.1 脆弱性, 3.2 流动性螺旋), 4. 共性与“奔向优质资产”（时刻 1）, 5. 流动性风险（时刻 0）, 6. 新的可检验预测, 7. 结论, 附录 A：现实世界的保证金约束 (A.1 对冲基金, A.2 商业银行和投资银行, A.3 做市商), 附录 B：证明 (命题 1–3, 4, 5, 6 的证明).

**Final top line** (Cards per branch): 1 引言（含摘要）(18) · 2 §1 (56) · 3 §2 (4) · 4 §3 (17) · 5 §4 (4) · 6 §5 (11) · 7 §6 (6) · 8 §7 (3) · 9 附录 A (24) · 10 附录 B (13) · 11 术语表 (121) · 12 参考文献 (67). 339 Cards before, 345 after: six new heads (§1, §2, §4, §5, §6, §7).

**Crossers.** Group 1 (引言–§2): head stays 引言; the §1 chain with the Model Card to a new §1 head, the §2 chain to a new §2 head; the Finding on S&P 500 futures margins (`1|d`) moved beside the introduction note that reports Figure 1 (`1|c|2|b`). Group 2 (§3–§4): head became §3 with 3.1 and 3.2 as two chains; the §4 chain to a new head. Group 3 (§5–附录 A.1): head became 附录 A by the tie rule (A held as many Cards as §5); §5, §6, §7 chains to new heads; A.1 chain and the concept Model Card stay. Group 4 (附录 A.2–附录 B, 命题 1–5): head became 附录 B; the A.2 chain (with its events) and the A.3 note moved to 附录 A; footnote 17 (`4|a|1|a`, marker in A.1) moved beside the cross-margin note `9|a|4`. Group 5 (命题 6 的证明) shares 附录 B: its head became the "命题 6 的证明" subsection under 附录 B.

**Models after the move:** `2|b` formal (market and funding liquidity model, filed under §1 where it starts), `9|d` concept (real-world margin and capital constraints, 附录 A). No model Card edited.

**Leads** (all `rewrite`): root index, structure Card `1|f`, heads `1`–`10` and `10|d` (命题 6 的证明); summaries with `小节索引` for §3, 附录 A, 附录 B, 命题 6. No Card outside the heads needed a correction. No source contradictions found (spot check: Proposition 1, $|\Lambda_1^j| = m_1^j(\phi_1 - 1)$).

**Gates.** `check.mjs`: top line as above, "339 Cards before, 345 now", no fault. `zt-check --tree`: no fault. `term-link relink` then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2026-12-30).** Line numbers match the bilingual source of `cited/plan.json`. Retargeted 168 `另见` Links in 66 Cards (footnotes 13, 17 and 18, printed outside their section, mapped to the note that holds their marker), kept 0, without a line number 0. No place line lacked a `另见` Link (addlink plan: 0 lines). Relink: `cards_changed` 0, `complete` true, `cards_refused` 0; `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate (2026-12-30)

Backup: `D:\zt\backups\zt-before-econ23-illustrate-20261230.sqlite3`. Formal head: `brunnermeier2009market/2|b` (formal Model Card). Module: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\brunnermeier2009market-2_b.mjs`.

**Figures (5).** Model Card: (1) the four dates and the backward solution order, (2) causal graph from $\Delta v_1$, $Z_1$, $\eta_1$ through the VaR margin $m_1^j$, capital $W_1$ and the shadow cost $\phi_1$ to $|\Lambda_1^j| = m_1^j(\phi_1 - 1)$, with the margin and loss spirals as feedback, (3) computed with the section 3 single-asset parameters ($\underline\sigma = 10$, $\theta = 0.3$, $p_0 = v_0 = 130$, $v_1 = 120$, $Z_1 = 30$, $\gamma = 0.05$, $x_0 = 0$, $W_1 = 900$, $\pi = 1\%$): the clients' required speculator position from (12) against the funding limit $W_1/m_1$ with the uninformed margin (23) in the limit $a \to 0$, with an $\eta_1$ slider and readouts (at $\eta_1 = 0$ the slack at $p_1 = v_1$ is $-0.24$ and the lowest crossing is at $p_1 \approx 36.1$; the caption states that Figure 3 of the paper uses $a = 1\%$ and so has higher equilibria), and the informed margin (21) against the uninformed margin (23) as functions of $\Lambda_1$, plus four change panels. Settings `|a`, `|b`, `|c`, `|f`: one figure each (martingale chain and schematic ARCH volatility; arrival table and margin constraint (4); the two VaR tails with the two information sets; schematic linear versus limited-liability utility). No digest axis chart in the model's Cards (Figures 3 to 7 are source images and were kept).

**直觉.** 0 written: every setting and 定义 part already had a full digest **直觉**, judged correct and kept.

**Gates.** `zt-check --model "brunnermeier2009market/2|b" --charts`: "5 chart(s) in 47 card(s); 0 lint fault(s); 0 card(s) without a figure; 0 card(s) without a full 直觉". `verify.mjs --model`: 0 lint, 0 render failure, light and dark pages looked at. `qa-box.mjs --key brunnermeier2009market`: "0/5 charts faulty, 0 faults". `term-link relink` then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0. `check-settings.mjs`: no fault (advice lines only).

## Claude's explanation cards (2026-12-30)

Backup: `D:\zt\backups\zt-before-econ23-explain-20261230.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|b` | formal | `2\|b\|c` | 14 | 2 |
| `9\|d` | concept | `9\|d\|b` | 2 | 0 |

20 cards in all. Gate: `explain-model.mjs check` 2 models, 20 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `2|b|a|f`: 时刻 0 的线性目标只是第 5 节的技术简化，已在 (31) 的解读卡中说明，不另立卡
- `9|d|a`: 对冲基金资本构成的叙述，没有公式，已在本框架的直觉卡与折价率解读卡中交代

## Final term-link convergence (2026-12-30)

After all three stages and the corrections, `zt-digest term-link -Step relink -CitationKey brunnermeier2009market` then `-PlanOnly`: `ok  brunnermeier2009market changed 20 added 131 repaired 0 refused 0 | plan 0 true` (plan: cards_changed, complete). `zt-check --tree`, settings, network, model and chart checks are the same as before the explanation pass.
