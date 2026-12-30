# Post-Digest Model Passes Report: `tversky1981framing`

- Owner: Xingtong Chen
- Generated: 2026-12-30 08:05 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=2 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=2, same_true=0, synced_terms=0 / 7 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-30)

Backup: `D:\zt\backups\zt-before-econ23-organize-20261230.sqlite3` (taken by the main session). Work folder: `D:\zt-digest\_post\econ23\tversky1981framing\`. Every write ran under `lockrun.mjs`.

**Source divisions** (`book.zh.md`): 决策框架与选择的心理学 (abstract, introduction and Problems 1–2), 前景的评估, 行动的框架化, 权变关系的框架化, 结果的框架化, 讨论. The paper has no subsections and no section numbers. The digest's `§1`–`§6` in the notes' source lines are its own numbering of these six sections.

**Final top line** (140 Cards, 136 before: four section leads created):

| Top | Card | Cards |
|---|---|---|
| 1 | 引言：同一决策问题换一种框架，偏好就会可预测地反转 | 29 |
| 2 | 前景的评估：前景理论用 S 形价值函数与非线性权重函数评估风险前景 | 20 |
| 3 | 行动的框架化：并发决策被分开框架化时，人们选中被占优的组合 | 32 |
| 4 | 权变关系的框架化：确定性效应与伪确定性效应改变人们对概率的反应 | 14 |
| 5 | 结果的框架化：参考点与心理账户决定结果被看作收益还是损失 | 11 |
| 6 | 讨论：偏好依赖框架，这对理性选择的连贯性与预测性标准提出疑问 | 3 |
| 7 | 术语表 | 30 |

There is no 参考文献 top Card: the digest built no Cited list.

**Crossers.** Group 1 held three sections in one note chain: the intro chain 1|b–1|b|4 stays under the rewritten group Card /1, and 1|b|5–9 and 1|b|10–12 moved under new leads /2 and /3. Group 2 held three sections: the old group Card became the 权变关系 lead /4 (chain 2|a–2|a|3), and 2|a|4–5 and 2|a|6–7 moved under new leads /5 and /6. The eleven Findings moved beside the notes that report their problem (Problems 1, 2, 3, 4, 5–7, 8–9). Model Cards, each whole and filed at the section where it starts: 1|j (Problems 1–2, s01), 2|b (prospect theory, formal, s02), 3|b (Problems 3–4, s03), 4|g (certainty and pseudocertainty, conceptual, s04), 5|b (reference points and mental accounts, conceptual, s05). The structure Card stays at /1|l.

**Leads.** rewrite: /1 and /4 (old group summaries), /1|l (structure Card), root index. Created and written: /2, /3, /5, /6. Corrected sentences that the moves made false: eleven Findings' source lines named the old group Card and now name the paper. One note (4|a) said 本组各问题, now 本节各问题. No source corrections: the percentages of Problems 1–10 and the sample sizes agree with `book.zh.md`.

**Gates.** `check.mjs`: top line as above, `136 Cards before, 140 now`, no fault. `zt-check --tree tversky1981framing`: `no fault` (the first two runs said `changing read view` while siblings wrote; the run under the lock was clean). `term-link -Step relink`: `cards_changed 0, complete true, cards_refused 0`; `-PlanOnly`: `cards_changed 0, complete true, cards_refused 0`.

**Cited Links (2026-12-30).** The tree has no Cited Cards, and no Cited or Term Card has a `（第 n 行）` place line or a `另见 [[tversky1981framing/N]]` Link: 0 lines retargeted, 0 kept, 0 added, 0 without a line number.

## Post-digest Stage 2: illustrate (2026-12-30)

Backup `D:\zt\backups\zt-before-econ23-illustrate-20261230.sqlite3`. Head `tversky1981framing/2|b` (formal). Module `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\tversky1981framing-2_b.mjs`.

**Figures (5).** Model Card: three parts (sequence of framing → value → weight → evaluation; causal graph from framing and prospect through $v$, $\pi$ and $V$ to choice and reversal; comparative statics with the paper's choice shares of problems 5–7 as bars, a 示意 $\pi(p)$ plot with the paper's probabilities .20, .25, .80, 1.0 marked, and panels for the two chapter-1 results). `|a`: the two stages and the split of a two-outcome prospect into $p$, $q$, $1-p-q$. `|b`: 示意 S-shaped value function with equal gain and loss marked. `|c`: 示意 decision weights with the $\pi(p)=p$ diagonal, open endpoints and the .1/.2/.4/.8 probabilities. `|d` (判据): the general and the separable evaluation formulas as chains. No digest chart existed; the paper's images (图 1, 图 2) stay.

**直觉.** 0 written: the digest's sections on `|a`, `|b`, `|c` are right and complete and stay.

**Gates.** `zt-check --model --charts`: `5 chart(s) in 13 card(s); 0 lint fault(s); 0 card(s) without a figure; 0 card(s) without a full 直觉`. `verify.mjs`: `0 lint fault(s); 0 render failure(s)` light and dark. `qa-box.mjs --key tversky1981framing`: `0/5 charts faulty, 0 faults`. `check-settings`: `settings: all in the setting part`; `check-premises`: `none used before their card`; `check-network`: `clean`; `check-model --stage final`: pass. `term-link -Step relink`: `cards_changed 0, complete true, cards_refused 0`; `-PlanOnly`: the same.

## Claude's explanation cards (2026-12-30)

Backup: `D:\zt\backups\zt-before-econ23-explain-20261230.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `1\|j` | empirical | `1\|j\|d` | 1 | 3 |
| `2\|b` | formal | `2\|b\|c` | 2 | 1 |
| `3\|b` | empirical | `3\|b\|d` | 1 | 3 |
| `4\|g` | concept | `4\|g\|b` | 0 | 1 |
| `5\|b` | concept | `5\|b\|b` | 0 | 1 |

18 cards in all. Gate: `explain-model.mjs check` 5 models, 18 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `3|b|a|5|a`, `3|b|b` (and the same claim in `3|b`, `3|b|a`, `3|b|a|2|b`, `3|b|a|2|c`, `3|b|a|5`, `3|b|a|5|b`): the cards said notes 11-13 are missing from the paper and that the real-payoff replication's sample size and distribution are not reported. Notes 11-13 are in the paper. The cards now give note 11: a new group (N = 126), outcomes reduced by a factor of 50, played with two fair coins, one participant in ten selected to play, a third all-positive decision added; 67% chose A, 86% chose D, 60% chose A and D, 6% chose B and C. Note 12 only lists literature; note 13 only cites other demonstrations of a reluctance to integrate concurrent options (Slovic and Lichtenstein 1968; Payne and Braunstein 1971) and gives no instruction wording. The limitation card's title is now `局限：其余组合比例与统计推断未披露`; the Model Card list and the data section follow. The facet label of `3|b|b` (`局限：引注缺失与数据披露不完整`) still names missing notes and was left, as facets are out of scope.

## Final term-link convergence (2026-12-30)

After all three stages and the corrections, `zt-digest term-link -Step relink -CitationKey tversky1981framing` then `-PlanOnly`: `ok  tversky1981framing changed 16 added 52 repaired 0 refused 0 | plan 0 true` (plan: cards_changed, complete). `zt-check --tree`, settings, network, model and chart checks are the same as before the explanation pass.
