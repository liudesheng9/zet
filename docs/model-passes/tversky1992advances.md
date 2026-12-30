# Post-Digest Model Passes Report: `tversky1992advances`

- Owner: Xingtong Chen
- Generated: 2026-12-30 08:05 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=2 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=10, same_true=0, synced_terms=0 / 21 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-30)

Backup: `D:\zt\backups\zt-before-econ23-organize-20261230.sqlite3` (taken by the main session). Work folder: `D:\zt-digest\_post\econ23\tversky1992advances\`. Every write ran under `lockrun.mjs`.

**Source divisions** (`book.zh.md`): 摘要 with the unheaded introduction and the first-page note; 1. 理论 with 1.1 累积前景理论, 1.2 与先前工作的关系, 1.3 价值与权重; 2. 实验 with 2.1 程序, 2.2 结果, 2.3 标度估计, 2.4 激励; 3. 讨论; 附录：公理化分析; 注释 (endnotes); 参考文献.

**Final top line** (308 Cards, 306 before: two section leads created):

| Top | Card | Cards |
|---|---|---|
| 1 | 摘要与引言：累积前景理论以累积决策权重扩展前景理论，并解释风险态度的四重模式 | 7 |
| 2 | 1. 理论：两部分累积泛函表征收益与损失，价值与权重都遵循敏感性递减 | 70 |
| 3 | 2. 实验：确定性等价物证实四重模式，并给出价值与权重函数的参数估计 | 72 |
| 4 | 3. 讨论：累积前景理论修正选择理论的三个要素，是一个描述性的近似理论 | 6 |
| 5 | 附录：公理化分析，双重匹配与符号共单调权衡一致性刻画累积前景理论 | 10 |
| 6 | 术语表 | 94 |
| 7 | 参考文献 | 48 |

**Crossers.** Group 1 held the abstract, the introduction, §1, §1.1 and §1.2 in one chain. The abstract and introduction notes (1|c–1|c|3) stay under the rewritten group Card /1. The §1 notes moved under the new lead /2 as the branches 2|a (§1 opening), 2|b (§1.1), 2|c (§1.2). Group 2 held §1.3 and §2.1–2.3. Its §1.3 chain moved under /2 as 2|d, with the two common-consequence Findings beside 2|d|1. The old group Card kept §2.1–2.3 and became the §2 lead /3, split into 3|a (§2.1), 3|b (§2.2), 3|c (§2.3). Group 3 held §2.4, §3 and the appendix. Its §2.4 chain moved under /3 as 3|d, and its §3 chain under the new lead /4. The old group Card kept the appendix chain and became the appendix Card /5. The five §2.2 Findings stand beside 3|b (four) and beside the Table 4 note 3|b|b (one). Model Cards, each whole: 2|e (formal, cumulative prospect theory, starts at §1.1), 2|f (empirical, common-consequence experiments, §1.3), 3|e (empirical, certainty-equivalent experiment and parameter estimates, §2). The structure Card stays at /1|e.

**Leads.** rewrite: /1, /3, /5 (old group summaries), /1|e (structure Card), root index. Created and written: /2, /4. Seven Findings' source lines named an old group Card and now name the paper and the subsection. No source corrections: the numbers checked against the source (53% of 156, 46% of 98, 22 of 25, 0.55, 403 correlations with 78% negative, 0.05, 0.88, 2.25, 0.61, 0.69) agree. The note 3|c|1 already records the misprinted denominator in the source's Table 6 note.

**Gates.** `check.mjs`: top line as above, `306 Cards before, 308 now`, no fault. `zt-check --tree tversky1992advances`: `no fault`. `term-link -Step relink`: `cards_changed 0, complete true, cards_refused 0`; `-PlanOnly`: `cards_changed 0, complete true, cards_refused 0`.

**Cited Links (2026-12-30).** The `第 n 行` numbers count lines of the bilingual file named in `cited/plan.json` (scholar file 8836, 839 lines), not of `book.zh.md`; `map.json` uses its headings, splits the 摘要 block into abstract (1|c), introduction (1|c|1–1|c|3) and the first-page note (1|c|a), and maps each endnote to the subsection that holds its marker. 150 place lines in 42 Cited Cards: 122 retargeted (34 摘要 lines to 1|c|1 and 1|c|2, 51 §1 lines to 2|a–2|d, 15 §2.2–2.3 lines to 3|b and 3|c, 12 §2.4 lines to 3|d, 10 §3 lines to /4), 28 already on the right target (appendix /5), 0 without a line number. `addlink` added a `另见` Link to 8 endnote place lines in 4 Cited Cards (2 to 3|c, 6 to /5). After the edits `retarget plan` and `addlink plan` show 0 to change. Relink `cards_changed 0`, `-PlanOnly` `cards_changed 0, complete true, cards_refused 0`; `zt-check --tree` `no fault`.

## Post-digest Stage 2: illustrate (2026-12-30)

Backup `D:\zt\backups\zt-before-econ23-illustrate-20261230.sqlite3`. Head `tversky1992advances/2|e` (formal, cumulative prospect theory). Module `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\tversky1992advances-2_e.mjs`.

**Figures (5).** Model Card: three parts (order of valuation: ranked prospect, $f=f^++f^-$, cumulative weights, $V(f)=\sum_i\pi_iv(x_i)$, axioms; causal graph from outcomes and events through the two parts, $v$, $W^\pm$/$w^\pm$ and $\pi_i$ to $V(f)$ and chapters 1–3; comparative statics computed from equations (5) and (6) with the paper's median estimates $\alpha=\beta=0.88$, $\lambda=2.25$, $\gamma=0.61$, $\delta=0.69$, sliders on $\lambda$ and $\gamma$, and the cumulative decision weights of the chapter-1 dice prospect: 0.231, 0.119, 0.105 for $-5,-3,-1$ and 0.085, 0.097, 0.239 for $2,4,6$). `|a`: the dice prospect with its positive and negative parts, and the three capacity properties. `|c`: shapes of $v$ (loss side steeper) and $w^\pm$ (concave near 0, convex near 1), 示意. `|d`: strict monotonicity on three states (示意 bars) and the four basic conditions. `|e`: comonotonicity as a table of state orderings, double matching, and the TC ⟹ CTC ⟹ SCTC strength order.

**直觉.** 0 written: the digest's sections are right and complete and stay. The criterion card `|b` takes no figure (optional).

**Gates.** `zt-check --model --charts`: `5 chart(s) in 24 card(s); 0 lint fault(s); 0 card(s) without a figure; 0 card(s) without a full 直觉`. `verify.mjs`: `0 lint fault(s); 0 render failure(s)` light and dark. `qa-box.mjs --key tversky1992advances`: `0/5 charts faulty, 0 faults`. `check-settings`: `settings: all in the setting part, as a dependency tree` (advice lines only). `check-network`: `clean`; `check-model --stage final`: pass. `check-premises`: one pointer hit in the digest text of `|b` (`$v(0)=0$`), not in a figure. `term-link -Step relink`: `cards_changed 0, complete true, cards_refused 0`; `-PlanOnly`: the same.

## Claude's explanation cards (2026-12-30)

Backup: `D:\zt\backups\zt-before-econ23-explain-20261230.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|e` | formal | `2\|e\|c` | 7 | 1 |
| `2\|f` | empirical | `2\|f\|d` | 1 | 3 |
| `3\|e` | empirical | `3\|e\|e` | 1 | 5 |

21 cards in all. Gate: `explain-model.mjs check` 3 models, 21 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

## Final term-link convergence (2026-12-30)

After all three stages and the corrections, `zt-digest term-link -Step relink -CitationKey tversky1992advances` then `-PlanOnly`: `ok  tversky1992advances changed 21 added 88 repaired 0 refused 0 | plan 0 true` (plan: cards_changed, complete). `zt-check --tree`, settings, network, model and chart checks are the same as before the explanation pass.
