# Post-Digest Model Passes Report: `kahneman2013prospect`

- Owner: Xingtong Chen
- Generated: 2026-12-30 08:05 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=1 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 5 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-30)

Backup: `D:\zt\backups\zt-before-econ23-organize-20261230.sqlite3` (taken by the main session). Work folder: `D:\zt-digest\_post\econ23\kahneman2013prospect\`. Every write ran under `lockrun.mjs`.

**Source divisions** (`book.zh.md`): 摘要 (title section, with note 1); 1. 引言; 2. 批判 with the unnamed opening part (prospects, the three tenets, method) and the subsections 确定性、概率与可能性, 反射效应, 概率性保险, 孤立效应; 3. 理论 with the unnamed opening part (editing and evaluation) and the subsections 价值函数, 权重函数; 4. 讨论 with 风险态度, 参考点转移, 拓展; 附录²; 参考文献. The `## 问题 n` headings of the source file are problem statements, not divisions.

**Final top line** (302 Cards, 302 before: no Card created):

| Top | Card | Cards |
|---|---|---|
| 1 | 摘要与引言：期望效用理论不足以描述风险选择，作者提出前景理论作为替代 | 5 |
| 2 | 2. 批判：确定性效应、反射效应、概率性保险与孤立效应违背期望效用理论 | 91 |
| 3 | 3. 理论：前景理论用编辑与评估两阶段、S 形价值函数与决策权重描述风险选择 | 60 |
| 4 | 4. 讨论：前景理论解释风险态度与参考点转移，并可推广到更多选择 | 12 |
| 5 | 附录：加性联合测量、乘法模型与分配性公理导出方程 (1) 的双线性表示 | 3 |
| 6 | 术语表 | 81 |
| 7 | 参考文献 | 49 |

**Crossers.** Group 1 held the abstract, §1 and most of §2 (problems 1–7) in one chain. The abstract and §1 notes (1|c, 1|c|1) stay under /1, which became the 摘要与引言 lead. The §2 opening chain moved under /2 as 2|a, and the problems 1–7 chain as 2|b. Group 2 (problem 8 and the rest of §2) became the §2 lead /2. Its problem 8 note joined the end of the 2|b chain, and its chain was split into the subsections 2|c (反射效应), 2|d (概率性保险), 2|e (孤立效应). Group 3 (§3 opening and 价值函数) became the §3 lead /3. The 价值函数 chain is the side branch 3|b. Group 4 held §3 权重函数 and §4 风险态度. The 权重函数 chain moved under /3 as 3|c. The old group Card kept 风险态度 (4|a) and became the §4 lead /4. Group 5 held §4 参考点转移 and 拓展 and the appendix. The two §4 chains moved under /4 as 4|b and 4|c. The old group Card kept the appendix chain and became the appendix Card /5. All 14 Findings now stand beside the notes that report them (problems 1, 2, 3, 4, 5, 6, 8, 3', 4', 7', 8', 9, 10). Model Cards, each whole, all under §2 or §3 where they start: 2|f (formal, expected utility baseline and the probabilistic insurance proposition), 2|g (empirical, the choice experiments), 2|h (conceptual, reflection and isolation effects), 3|d (formal, prospect theory). The structure Card stays at /1|m.

**Leads.** rewrite: /1, /2, /3, /4, /5 (all old group summaries), /1|m (structure Card), root index. No demote, no Card created. Fourteen Findings' source lines named an old group Card and now name the paper and §2. No source corrections: the numbers checked against the source (82%, 83%, 61%, 80%, 65%, 78%, 67%, 73%, Table I 92/58/92/70%, 80% for problem 9, 78% of 141 for problem 10, 72% and 83% for problems 14 and 14') agree.

**Gates.** `check.mjs`: top line as above, no fault (Card count unchanged). `zt-check --tree kahneman2013prospect`: `no fault`. `term-link -Step relink`: `cards_changed 0, complete true, cards_refused 0`; `-PlanOnly`: `cards_changed 0, complete true, cards_refused 0`.

**Cited Links (2026-12-30).** The `第 n 行` numbers count lines of the bilingual file named in `cited/plan.json` (scholar file 8683, 1,328 lines), not of `book.zh.md`; `map.json` uses its section and subsection headings. 126 place lines in 44 Cited Cards: 116 retargeted (to the subsection Cards 1|c|1, 2|a–2|e, 3|a–3|c, 4|a–4|c), 10 already on the right target (appendix /5), 0 without a line number. `addlink plan` found 0 place lines without a `另见` Link. After the edits `retarget plan` shows 0 to change. Relink `cards_changed 0`, `-PlanOnly` `cards_changed 0, complete true, cards_refused 0`; `zt-check --tree` `no fault`.

## Post-digest Stage 2: illustrate (2026-12-30)

Backup `D:\zt\backups\zt-before-econ23-illustrate-20261230.sqlite3`. Heads `kahneman2013prospect/2|f` (formal, expected-utility benchmark) and `kahneman2013prospect/3|d` (formal, prospect theory). Modules `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\kahneman2013prospect-2_f.mjs` and `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\kahneman2013prospect-3_d.mjs`.

**Figures, `2|f` (5).** Model Card: three parts (order of evaluation: prospect, asset integration, expectation principle, criterion, concavity; causal graph from prospect, assets $w$ and $u$ through final wealth and $U$ to the criterion and the two chapters; comparative statics: the probabilistic-insurance proposition on the normalized wealth line, $u=z^a$, $p=0.4$, $y$ from the indifference condition, sliders on $r$ and $a$ with the read-out $u(w-ry)-(1-rp)$, beside the paper's problem 9 answers 20/80 %). `|a`: prospects as outcome–probability bars (problem 1's A, $(x,p)$, $(x)$). `|b`: the expectation principle as a chain, with problem 3's A. `|c`: asset integration on a final-wealth line and the acceptance condition. `|d`: strictly concave $u$ with equal money steps giving smaller utility steps (示意).

**Figures, `3|d` (6).** Model Card: three parts (editing then evaluation in five steps; causal graph from prospect and reference point through editing, $v$ and $\pi$ to $V$ and the four chapter-3 results; comparative statics: $v$ with a slider on the loss-side steepness and $\pi$ with a slider on its curvature, both 示意 because the 1979 paper gives no functional forms, with the read-out $\pi(.34)+\pi(.66)$, beside the paper's modal shares in problems 13, 13', 14, 14': 82, 70, 72, 83 %). `|a`: the two phases and the three classes of simple prospects. `|b`: the six editing operations with the paper's examples. `|c`: S-shaped $v$, concave for gains and convex for losses, symmetric (the setting does not fix relative steepness). `|d`: $\pi$ monotone with $\pi(0)=0$, $\pi(1)=1$ and the low-probability region (示意). `|f`: the appendix axiom groups and what each gives, leading to chapter 4.

**直觉.** 0 written: every setting, assumption and 定义 section from the digest is right and complete and stays. The criterion cards `2|f|a|e` and `3|d|a|e` take no figure (optional).

**Gates.** `zt-check --model --charts`: `2|f`: `5 chart(s) in 16 card(s); 0 lint fault(s); 0 card(s) without a figure; 0 card(s) without a full 直觉`; `3|d`: `6 chart(s) in 33 card(s); 0 lint fault(s); 0 card(s) without a figure; 0 card(s) without a full 直觉`. `verify.mjs`: `0 lint fault(s); 0 render failure(s)` for both, light and dark. `qa-box.mjs --key kahneman2013prospect`: `0/11 charts faulty, 0 faults`. `check-settings`: `settings: all in the setting part, as a dependency tree` for both (advice lines only, unchanged). `check-network`: `clean`; `check-model --stage final`: pass. `check-premises`: `2|f` none; `3|d` one pointer hit in the digest text of `|a|c` (`$v(0)=0$` named as "(0)"), not in a figure. `term-link -Step relink`: `cards_changed 0, complete true, cards_refused 0`; `-PlanOnly`: the same.

## Claude's explanation cards (2026-12-30)

Backup: `D:\zt\backups\zt-before-econ23-explain-20261230.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|f` | formal | `2\|f\|c` | 5 | 2 |
| `2\|g` | empirical | `2\|g\|d` | 1 | 4 |
| `2\|h` | concept | `2\|h\|b` | 0 | 1 |
| `3\|d` | formal | `3\|d\|c` | 9 | 1 |

27 cards in all. Gate: `explain-model.mjs check` 4 models, 27 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

## Final term-link convergence (2026-12-30)

After all three stages and the corrections, `zt-digest term-link -Step relink -CitationKey kahneman2013prospect` then `-PlanOnly`: `ok  kahneman2013prospect changed 24 added 119 repaired 0 refused 0 | plan 0 true` (plan: cards_changed, complete). `zt-check --tree`, settings, network, model and chart checks are the same as before the explanation pass.
