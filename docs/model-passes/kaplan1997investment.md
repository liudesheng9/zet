# Post-Digest Model Passes Report: `kaplan1997investment`

- Owner: Xingtong Chen
- Generated: 2026-12-25 11:29 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=False |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=1 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=10, same_true=0, synced_terms=0 / 26 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Escalations / Handoffs (`post_digest_handoff.json`)

- `{"key": "kaplan1997investment", "stage": "post-import", "model": "kaplan1997investment/4|b", "reason": "refers_candidate_empirical_to_empirical", "detail": "kaplan1997investment/4|b|a|1 has `参照 [[kaplan1997investment/3|b]]：本假说来自它的预测。`, but 3|b is an empirical model (not a formal theory model). 4|b tests the Q measurement-error alternative explanation for 3|b's reverse-ordering finding; wiring 依赖 to an estimate card (e.g., 3|b|a|5|b) is not protected by imports.mjs isSingletonImport and would upgrade to 整块, pulling 3|b's empirical closure (and transitively 1|d) into 4|b. Left as 参照 for human/coordinator review (optionally clarify prose note)."}`
- `{"key": "kaplan1997investment", "stage": "post-import", "model": "kaplan1997investment/5|b", "reason": "refers_candidate_empirical_to_empirical", "detail": "kaplan1997investment/5|b|a|1 has `参照 [[kaplan1997investment/3|b]]：本假说来自它的预测。`, but 3|b is an empirical model (not a formal theory model). 5|b tests the financial-distress alternative explanation for the constrained firms in 3|b's sample; wiring 依赖 to 3|b parts is not protected by imports.mjs isSingletonImport and would expand into 整块 empirical closure. Left as 参照 for human/coordinator review (optionally clarify prose note)."}`
- `{"key": "kaplan1997investment", "stage": "post-import", "model": "kaplan1997investment/4|b", "reason": "refers_candidate_empirical_to_empirical", "detail": "kaplan1997investment/4|b|a|1 has `参照 [[kaplan1997investment/3|b]]：本假说来自它的预测。`, but 3|b is an empirical model (not a formal theory model). 4|b tests the Q measurement-error alternative explanation for 3|b's reverse-ordering finding; wiring 依赖 to an estimate card (e.g., 3|b|a|5|b) is not protected by imports.mjs isSingletonImport and would upgrade to 整块, pulling 3|b's empirical closure (and transitively 1|d) into 4|b. Left as 参照 for human/coordinator review (optionally clarify prose note)."}`
- `{"key": "kaplan1997investment", "stage": "post-import", "model": "kaplan1997investment/5|b", "reason": "refers_candidate_empirical_to_empirical", "detail": "kaplan1997investment/5|b|a|1 has `参照 [[kaplan1997investment/3|b]]：本假说来自它的预测。`, but 3|b is an empirical model (not a formal theory model). 5|b tests the financial-distress alternative explanation for the constrained firms in 3|b's sample; wiring 依赖 to 3|b parts is not protected by imports.mjs isSingletonImport and would expand into 整块 empirical closure. Left as 参照 for human/coordinator review (optionally clarify prose note)."}`

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-organize-20261226.sqlite3` (made by the main session before the batch). Scratch: `D:\zt-digest\_post\econ40\kaplan1997investment\`.

**Source divisions** (`book.zh.md`): 摘要与引言; I. 理论框架 (A 融资约束的定义, B 融资约束对投资的影响); II. 样本; III. 分类方案 (A 说明, B 分类结果 with 表 III–IV, C 整体财务状态); IV. 回归结果 (A–E); V. 结果讨论 (引子, A 投资机会代理, B 异常值, C 财务困境); VI. 对既有研究的含义 (表 XII printed inside it); VII. 结论; 附录 (financial status by firm-year). Top line = these nine divisions, then 术语表 and 参考文献.

**Final top line** (Cards per branch): 1 引言 (6) · 2 I. 理论框架 (24) · 3 II. 样本 (6) · 4 III. 分类方案 (56) · 5 IV. 回归结果 (73) · 6 V. 结果讨论 (43) · 7 VI. 对既有研究的含义 (12) · 8 VII. 结论 (6) · 9 附录 (1) · 10 术语表 (74) · 11 参考文献 (35). 337 Cards (336 before, +1 from the §I demote).

**Crossers and how they were settled.** Group 1 held 引言, §I and §II in one Direct chain: cut into 引言 (1|c chain kept under top Card 1), §I (1|c|3 → I.A, 1|c|4..1|c|7 → I.B) and §II (1|c|8 head, 1|c|9..1|c|10 as its Side chain). Group 3 held §III.C and §IV.A–C: 3|a (§III.C) went to §III as its C subsection; the chain 3|a|1..3|a|8 was split into IV.A, IV.B, IV.C under top Card 3. Group 4 held §IV.D–E and §V.A–B: IV.D/IV.E went to §IV, the rest stayed under top Card 4 as §V. Group 5 held §V.C, §VI, §VII and 附录: 5|a (§V.C) went to §V, the §VI chain stayed under top Card 5, §VII (5|a|6 + 5|a|7) and 附录 (5|a|7|a) became top Cards. Every Finding moved beside the note that reports its table (表 I, II, III panels, IV, V, VI, VII, X, XI, XII); events stayed beside their notes. Models (whole, unedited) after the move: `2|b|b` formal single-period model (level 3, §I.B); `4|a|c` concept classification scheme (level 3, §III.A); `4|b|4|a` empirical ordered logit (level 4, §III.B 表 IV note); `5|a|a` empirical FHP panel regressions (level 3, §IV.A); `6|b|a` empirical Euler-equation test (level 3, §V.A); `6|d|b` empirical distress check (level 3, §V.C); `7|h|1|a` concept prior-criteria critique (level 4, §VI); `8|a|a` concept two roots of non-monotonicity (level 3, §VII).

**Leads.** rewrite: 1 (引言), 4 (§III), 5 (§IV), 6 (§V), 7 (§VI; group summary turned into a §VI head), the structure Card 1|h and the root index. demote: 2 (§I; new summary, old §I.A head is now 2|a, §I.B 2|b). Clean titles (no other change): 3 → "II. 样本：…", 8 → "VII. 结论：…". 34 Findings whose source line linked a digest group Card now link the key (`来源：[[kaplan1997investment]] …`).

**Source corrections.** None needed in the Cards read (spot checks of 表 III/V/XII numbers against `book.zh.md` agreed).

**Gates.** `check.mjs`: top line as above, only "336 Cards before, 337 now" (the demote). `zt-check --tree kaplan1997investment`: no fault. Term relink: `cards_changed` 0, `complete` true, `cards_refused` 0; `-PlanOnly` the same.

**Cited Links (2026-12-26).** The `第 n 行` numbers count lines of the bilingual source (scholar file 5393, 1,148 lines), not `book.zh.md`; `map.json` has 37 heading/paragraph entries. 104 place lines retargeted in 32 Cited/Term Cards, 0 kept, 0 without a line number; 0 place lines lacked a 另见 Link (addlink plan: 0). After the edits: term relink `cards_changed` 0, `complete` true, `cards_refused` 0 (PlanOnly the same); `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-illustrate-20261226.sqlite3`. One formal model in the book, head `kaplan1997investment/2|b|b` (single-period investment model with an external-finance wedge, §I.B). Module: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\kaplan1997investment-2_b_b.mjs`. Writes went through `lockrun.mjs` (tag ill-C).

**Figures (4).**
- Model Card `2|b|b`, three parts: (1) 决策与求解顺序, a stepped sequence from the givens through program (1), FOC (2), the first-order responses (3)/(4) and the curvature condition (5)–(6); (2) 因果结构, an ELK graph from $W$, $k$, $F(I)$, $C(E,k)$ through $I$, $E=I-W$ and $1+C_1$ to $dI/dW$, $dI/dk$, $d^2I/dW^2$; (3) 比较静态, a formal d3 plot of $F_1(I)$ against the kinked cost line $1+C_1(I-W,k)$ with sliders for $W$ and $k$, the crossing $I^*$ marked on both axes and read-outs of $I^*$, (3) and (4), beside three panels that open the result Cards. The numerical example is $F(I)=I^{0.5}$, $C(E,k)=kE^2/2$ (the paper's own counterexample form, parameter values chosen and stated in the figure).
- Setting `2|b|b|a`: the funds identity $W+E=I$ and the profit $F(I)-C(E,k)-I$ as two chains, and $E$, $k$ → $C(E,k)$.
- Assumption `2|b|b|a|c`: two 示意 plots (`ticks: []`): concave increasing $F(I)$, and convex increasing $C(E,k)$ for low and high $k$.
- Boundary `2|b|b|a|1|c|b`: the digest's hand-drawn HTML/script chart was rebuilt with the kit. It is a formal plot of $dI/dW$ against $W$ on the interior range $W<0.25$, computed from FOC (2) and (3), with a $k$ slider and read-outs at $W=0$ and $W=0.24$. The message is kept: the sensitivity rises with $W$.

**直觉.** The three owned setting Cards (`|a`, `|a|b` 定义, `|a|c` 假设 1) already had full digest **直觉** sections. They were read, judged right and complete, and kept unchanged. The module writes no 直觉 and no 解读 Card.

**Gates.** `zt-check --model kaplan1997investment/2|b|b --charts`: 4 charts in 17 Cards, 0 lint faults, 0 Cards without a figure, 0 without a full 直觉. `verify.mjs --model`: 0 lint faults, 0 render failures, light and dark clean. `qa-box.mjs --key kaplan1997investment`: 0 of 4 charts with a fault. A rerun of `apply.mjs` prints `same` for every Card. Term relink: `cards_changed` 0, `complete` true, `cards_refused` 0, and `-PlanOnly` gives the same. `check-settings.mjs 2|b|b`: `settings: all in the setting part, as a dependency tree`. Three advice lines name the 额外假设 clauses in the result Cards `|1|a`, `|1|b` and `|1|c`. Those lines are digest text that this pass did not touch.
