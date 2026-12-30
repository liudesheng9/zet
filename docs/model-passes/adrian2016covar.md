# Post-Digest Model Passes Report: `adrian2016covar`

- Owner: Xingtong Chen
- Generated: 2026-12-30 08:05 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=1 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 19 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-30)

Backup: `D:\zt\backups\zt-before-econ23-organize-20261230.sqlite3`. Scratch: `D:\zt-digest\_post\econ23\adrian2016covar\`.

**Source divisions** (`book.zh.md`): 摘要 with the unheaded 引言; I. 文献综述 (A–C); II. CoVaR 方法论 (A–E); III. ΔCoVaR 的估计 (preamble, A–G); IV. Forward-ΔCoVaR (preamble, A–C); V. 结论; 附录 I. 通过分位数回归估计 CoVaR; 附录 II. 稳健性检验 (A GARCH ΔCoVaR, B 替代金融体系损失指标); 附录 III. 数据说明 (A, B); 附录 IV. 图 1 中的金融机构名单; 参考文献. Each appendix is its own top Card.

**Final top line** (Cards per branch): 1 引言（含摘要）(18) · 2 §I 文献综述 (4) · 3 §II CoVaR 方法论 (63, with the formal model `3|f`) · 4 §III ΔCoVaR 的估计 (116, with the empirical model `4|i`) · 5 §IV Forward-ΔCoVaR (31) · 6 §V 结论 (2) · 7 附录 I (4) · 8 附录 II (19) · 9 附录 III (6) · 10 附录 IV (2) · 11 术语表 (137) · 12 参考文献 (64). 464 Cards before, 467 after: three new heads (§V `6`, 附录 I `7`, 附录 IV `10`).

**Crossers.** Six of seven groups were crossers. Group 1 (引言 + §I): head stays as 引言; the three §I notes became `2|a`–`2|c` under group 4's head, which had lost all its §III notes and now leads §I. Group 2 (§II.A–D): head leads §II, its chain split by subsection (`3|a`–`3|d`). Group 3 (§II.E + §III preamble, A, B + empirical model): head leads §III; §II.E moved to `3|e`. Group 4 (§III.C–F): its notes became `4|d`–`4|g`. Group 5 (§III.G + §IV preamble, A, B): head leads §IV; §III.G moved to `4|h`. Group 6 (§IV.C, §V, 附录 I, 附录 II.A): head leads 附录 II; §IV.C went to `5|d`, §V and 附录 I under new heads. Group 7 (附录 II.A table note, II.B, III, IV): head leads 附录 III; II.B moved to `8|m`, the Figure 7/Table 9 note beside `8|a|3`, 附录 IV under a new head. Every Finding and Event stands beside the note that reports it.

**Models after the move:** `3|f` formal (39 Cards, was `2|b`), `4|i` empirical (87 Cards, was `3|b`). No model Card edited.

**Leads** (all `rewrite`): root index, structure Card `1|e` (事件 list kept, `## 附录` added), heads `1`–`10`, with 小节索引 in §I, §II, §III, §IV, 附录 II and 附录 III. 24 Finding source Links that named the wrong section head after the moves were corrected (§III.D/§III.G → `4`, §IV.C → `5`, 附录 II.A/II.B → `8`). One source label corrected: `1|c|4|a` (Figure 1 is discussed in the 引言, not §I) now reads `来源：[[adrian2016covar/1]] 引言、图 1`. No other source contradictions found.

**Gates.** `check.mjs`: top line as above, "464 Cards before, 467 now", no fault. `zt-check --tree`: no fault. `term-link relink` then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2026-12-30).** Line numbers match the bilingual source of `cited/plan.json` (1,367 lines), not `book.zh.md`. Map at subsection level, footnote 11 (lines 743/745) mapped to its footnote Card `5|a|a`. Retargeted 143 `另见` Links in 55 Cards, 12 already right, kept 0, without a line number 0. No place line lacked a `另见` Link (addlink plan: 0 lines). Relink: `cards_changed` 0, `complete` true, `cards_refused` 0; `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate (2026-12-30)

Backup `D:\zt\backups\zt-before-econ23-illustrate-20261230.sqlite3`. Head `adrian2016covar/3|f` (formal, a measurement framework with no game). Module `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\adrian2016covar-3_f.mjs`.

**Figures (8).** Model Card: three parts (order of measurement and estimation: loss, $VaR_q^i$, equal-probability event, $CoVaR$/$\Delta CoVaR$, estimation by quantile regression or the Gaussian closed form; causal and feedback graph from the unobserved shocks and the state through the loadings to the two losses, with the cross feedback, to $\Delta CoVaR$ and its readings, regulation feeding back to leverage; comparative statics: the conditional distribution of system loss under (II.1) with $\sigma^{\text{system}}=1$, $q=99\%$, slider on $\rho^i$, the shift $\Delta CoVaR=\Phi^{-1}(.99)\rho^i$ marked and read out, beside the chapter-1 multiplier $\bar\sigma^{ii}/\sigma^{ii}=1/(1-\sigma^{ij}\sigma^{ji})$). `|a`: the two periods and the loss convention, the two kinds of object. `|d`: Assumption 1 as equal tail areas with different thresholds for a low- and a high-risk institution (示意, normal, $q=95\%$). `|e`: the reduced-form feedback system (3)–(4). `|e|a`: Assumption 2, independent unobserved shocks against observed losses. `|f`: (I.1) as location plus scale times error, with footnote 12's extension. `|f|a`: Assumption 3's moment conditions and what they make of location and scale. `|g`: equal-density ellipses of (II.1) with a slider on $\rho_t^i$, beside equation (7).

**直觉.** 0 written: the digest's sections (settings, assumptions, the 定义 cards `|b` and `|c`) are right and complete and stay. The 定义 and criterion cards take no figure (optional).

**Gates.** `zt-check --model --charts`: `8 chart(s) in 39 card(s); 0 lint fault(s); 0 card(s) without a figure; 0 card(s) without a full 直觉`. `verify.mjs`: `0 lint fault(s); 0 render failure(s)` light and dark. `qa-box.mjs --key adrian2016covar`: `0/8 charts faulty, 0 faults`. `check-settings`: `settings: all in the setting part, as a dependency tree` (advice lines only). `check-network`: `clean`; `check-model --stage final`: pass. `check-premises`: six pointer hits, all in digest text (the 直觉 of `|f` names (I.2)–(I.3); chapters 2 and 3 name their own equations), none in a figure. `term-link -Step relink`: `cards_changed 0, complete true, cards_refused 0`; `-PlanOnly`: the same.

## Claude's explanation cards (2026-12-30)

Backup: `D:\zt\backups\zt-before-econ23-explain-20261230.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `3\|f` | formal | `3\|f\|c` | 11 | 3 |
| `4\|i` | empirical | `4\|i\|d` | 2 | 6 |

24 cards in all. Gate: `explain-model.mjs check` 2 models, 24 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `3|f`, `3|f|a|2`, `3|f|a|2|a|b`: the Model Card's structure list and result table and the chapter 2 card copied the old title of `3|f|a|2|a` with a leading minus, $\Delta CoVaR_{q,t}^{j|i} = -\Phi^{-1}(q)\sigma_t^j\rho_t^{ij}$; they now show the positive form that the result card itself states. The boundary card `3|f|a|2|a|b` said the sign gap between (6) and (II.6) came from a left-tail versus right-tail convention; its title and that sentence now say the leading minus in (6) is a misprint, because Section II.A defines $X^i$ as the return loss with $VaR_q^i>0$ for $q>50$, under which $\Delta CoVaR = \beta\,\Delta VaR = \Phi^{-1}(q)\sigma^j\rho$ (Section II.C eq. (6) prints the minus; Appendix II.A eq. (II.6) is positive). The result card `3|f|a|2|a` already gave the positive form with a note on the misprint and was not changed.

## Final term-link convergence (2026-12-30)

After all three stages and the corrections, `zt-digest term-link -Step relink -CitationKey adrian2016covar` then `-PlanOnly`: `ok  adrian2016covar changed 23 added 50 repaired 0 refused 0 | plan 0 true` (plan: cards_changed, complete). `zt-check --tree`, settings, network, model and chart checks are the same as before the explanation pass.
