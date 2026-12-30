# Post-Digest Model Passes Report: `tversky1991loss`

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

Backup: `D:\zt\backups\zt-before-econ23-organize-20261230.sqlite3` (taken by the main session). Work folder: `D:\zt-digest\_post\econ23\tversky1991loss\`. Every write ran under `lockrun.mjs`.

**Source divisions** (`book.zh.md`): the title section (abstract and introduction); I. 经验证据 (run-in parts I.a 即时禀赋, I.b 现状偏差, I.c 改进与权衡, I.d 优势与劣势, which the source file does not set as headings); II. 参考依赖 with the subsections 损失厌恶, 敏感性递减, 恒定损失厌恶; III. 损失厌恶的含义; 附录; 参考文献.

**Final top line** (138 Cards, 136 before: two section leads created):

| Top | Card | Cards |
|---|---|---|
| 1 | 引言：参考依赖、损失厌恶与敏感性递减从风险选择推广到无风险选择 | 9 |
| 2 | I. 经验证据：参考点变化在无风险选择中造成禀赋效应、现状偏差与偏好反转 | 10 |
| 3 | II. 参考依赖：用带参考状态的偏好关系定义损失厌恶、敏感性递减与恒定损失厌恶 | 32 |
| 4 | III. 损失厌恶的含义：买卖价差、交易、谈判、公平与工资粘性，以及损失厌恶是否理性 | 10 |
| 5 | 附录：可加恒定损失厌恶表示定理的证明 | 5 |
| 6 | 术语表 | 37 |
| 7 | 参考文献 | 34 |

**Crossers.** Group 1 held the introduction, §I and the first half of §II in one note chain (1|c–1|c|9). The intro note 1|c stays under the rewritten group Card /1. The chain 1|c|1–6 moved under the new lead /2. 1|c|7 (the §II preamble) and 1|c|8–9 (损失厌恶) moved under the new lead /3. Group 2 held the rest of §II and all of §III. Its 敏感性递减 chain (2|a–2|a|2) and 恒定损失厌恶 chain (2|a|3–2|a|4) moved under /3 as two more subsection branches. The old group Card kept the §III chain and became the §III lead /4. In §II each subsection is a Side branch of /3, opened by its first note (3|b, 3|c, 3|d). Findings now stand beside the notes that report them: dinner (2|a|4|a), part-time job (2|a|5|a), 2.5:1 gamble (3|d|1|a|a). Model Cards, each whole: 1|f (conceptual, starts in the abstract), 3|e (formal, level 21 Cards, starts at §II), 4|c (conceptual, §III). The structure Card stays at /1|h.

**Leads.** rewrite: /1 and /4 (old group summaries), /5 (appendix: its position line named the old group Card for 恒定损失厌恶, now §II /3), /1|h (structure Card), root index. Created and written: /2, /3. Three Findings' source lines named an old group Card and now name the paper and the subsection. No source corrections: the numbers checked against the source (7.12/7.00 vs 3.12/3.50 dollars, about 90%, 0.17, 81% vs 52%, 70% vs 33%, 2.5:1) agree.

**Gates.** `check.mjs`: top line as above, `136 Cards before, 138 now`, no fault. `zt-check --tree tversky1991loss`: `no fault`. `term-link -Step relink`: `cards_changed 1, complete true, cards_refused 0`; `-PlanOnly`: `cards_changed 0, complete true, cards_refused 0`.

**Cited Links (2026-12-30).** The `第 n 行` numbers count lines of the bilingual file named in `cited/plan.json` (scholar file 8834, 622 lines), not of `book.zh.md`; `map.json` uses its headings. 93 place lines in 17 Cited Cards: 45 retargeted (16 §I lines from /1 to /2, 8 §II lines to 3|a, 15 恒定损失厌恶 lines to 3|d, 6 intro lines to 1|c), 48 already on the right target (§III /4, 附录 /5), 0 without a line number; `addlink plan` found 0 place lines without a `另见` Link. After the edits `retarget plan` shows 0 to change. Relink `cards_changed 0`, `-PlanOnly` `cards_changed 0, complete true, cards_refused 0`; `zt-check --tree` `no fault`.

## Post-digest Stage 2: illustrate (2026-12-30)

Backup `D:\zt\backups\zt-before-econ23-illustrate-20261230.sqlite3`. Head `tversky1991loss/3|e` (formal). Module `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\tversky1991loss-3_e.mjs`.

**Figures (4).** Model Card: three parts (order of argument from reference state to the representation theorem; causal graph reference state and option → advantage/disadvantage $[x_i,r_i]$ → $R_i$ → $U_r=R_1+R_2$ → endowment effect and status quo bias, with panels for the three axioms; comparative statics: figure V recomputed with linear $u_i$, $\lambda_1=2$, $\lambda_2=3$, sliders on both coefficients and slope read-outs, beside the paper's mug valuations 7.12/7.00 against 3.12/3.50 dollars, and panels for the three results). `|a`: choice set, reference states and the quadrants around $r$ (示意). `|b`: Assumption 1 as better/worse regions around $y$ and a continuous indifference curve (示意). `|c`: Assumption 2, the cancellation condition as a chain and reference interlocking redrawn after figure VI (示意).

**Source note for the owner.** The constant-loss-aversion formula in `3|e|a|2|a` (and in `book.zh.md`) divides a loss by $\lambda_i$. Figure V (upper-left quadrant steepest, lower-right flattest) and the reading of $\lambda\approx 2$ from the mug data need a loss counted $\lambda_i$ times. The plot follows figure V and its note says so; no Card text was changed.

**直觉.** 0 written: the digest's sections on `|a`, `|b`, `|c` and the 定义 parts `|1|a`, `|1|c`, `|2|a` are right and complete and stay.

**Gates.** `zt-check --model --charts`: `4 chart(s) in 21 card(s); 0 lint fault(s); 0 card(s) without a figure; 0 card(s) without a full 直觉`. `verify.mjs`: `0 lint fault(s); 0 render failure(s)` light and dark. `qa-box.mjs --key tversky1991loss`: `0/4 charts faulty, 0 faults`. `check-settings`: `settings: all in the setting part`; `check-premises`: `none used before their card`; `check-network`: `clean`; `check-model --stage final`: pass. `term-link -Step relink`: `cards_changed 0, complete true, cards_refused 0`; `-PlanOnly`: the same.

## Claude's explanation cards (2026-12-30)

Backup: `D:\zt\backups\zt-before-econ23-explain-20261230.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `1\|f` | concept | `1\|f\|b` | 0 | 1 |
| `3\|e` | formal | `3\|e\|c` | 1 | 3 |
| `4\|c` | concept | `4\|c\|b` | 0 | 1 |

9 cards in all. Gate: `explain-model.mjs check` 3 models, 9 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Left as it is:** `3|e|a|2|a`: the loss branch written as $(u_i(x_i)-u_i(r_i))/\lambda_i$, read against Figure V ($\lambda_1=2,\lambda_2=3$) and the mug estimate (about 2) as a multiplier, is the paper's own form (Section II definition of constant loss aversion and Lemma 1); the card copies it faithfully and the 解读 cards already name the inconsistency.
- **Left as it is:** `3|e|a|b` (stale list, chapter-missing `第 3 章`): the card says the representation result is taken from Varian (1984) 第 3 章, which is chapter 3 of Varian's book, cited by the paper as `Varian [1984], Ch. 3`; it is not a model chapter.

## Final term-link convergence (2026-12-30)

After all three stages and the corrections, `zt-digest term-link -Step relink -CitationKey tversky1991loss` then `-PlanOnly`: `ok  tversky1991loss changed 9 added 57 repaired 0 refused 0 | plan 0 true` (plan: cards_changed, complete). `zt-check --tree`, settings, network, model and chart checks are the same as before the explanation pass.
