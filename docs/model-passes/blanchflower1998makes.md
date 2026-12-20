# Post-Digest Model Passes Report: `blanchflower1998makes`

- Owner: Xingtong Chen
- Generated: 2026-11-29 15:22 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `clean` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 8 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-11-29)

- Backup: `D:\zt\backups\zt-before-iof17-organize-2026-11-29.sqlite3` (batch backup taken before the IOF-17 organize pass).
- Prerequisites: tree unlocked; `get_terms` coverage `missing 0` (21 rows, 21 published); the run report's single `termcards plan_stale` gap is understood (Term Cards were published afterwards).
- Source structure (from `D:\zt-digest\blanchflower1998makes\book.zh.md`): front matter (title, abstract, epigraph, acknowledgement), §I–§VII without subsections, Appendix A (proofs of Propositions 1–2, 3, 4), Appendix B (four numbered data sources), Appendices C, D, E (one or two tables each), references.
- Top line now: 1 摘要与 I. 引言 · 2 II · 3 III · 4 IV · 5 V · 6 VI · 7 VII · 8 附录 A · 9 附录 B · 10 附录 C · 11 附录 D · 12 附录 E · 13 术语表 · 14 参考文献. The short front matter (abstract, epigraph, acknowledgement) opens the first division (`1|a`) instead of taking its own top Card.
- Crossers and how each was settled:
  - Old top Card 9 held Appendix B and Appendix C. The Appendix C table card (old `9|a|2`) moved to the top line as `10`; `9` is now Appendix B only.
  - Table 5 preview (old `4|a|7|a`) and its Finding (old `4|j`) were filed under §IV because the table is printed inside §IV; §V is the section that reads them (`5|a|1` rests on the table). Moved to §V as `5|a|1|a` and `5|b` (first of the §V Findings).
  - Table 9 (old `5|a|3|a`) was printed inside §V but is read in §VI (`6|a|1` rests on it). Moved to `6|a|1|a`.
  - The §I chain hung on the abstract card as its Direct line. It now stands as its own Side branch `1|b` (with footnote `1|b|a`), beside the abstract `1|a`; order 1|a, 1|b, 1|c (Finding), 1|d (structure card).
  - The moved Cards keep their original source lines (`§IV 表5`, `§5`): they state where the table is printed and stay true.
- Summary leads (rewrite): `1` (摘要与 §I, index of 1|a and 1|b), `8` (Appendix A, index of 8|a and 8|a|1), `9` (Appendix B, index of 9|a and 9|a|1); `11` (Appendix D) kept its text with the position sentence corrected for the split of Appendices B and C. The root index lists the new top line; the structure card `1|d` now names Appendix B and Appendix C separately. §II–§VII and Appendices C and E have no subdivisions, so their heads stayed as they were.
- Whole units unchanged: Model Cards `2|b` (24 Cards), `3|b` (63), `6|b` (42).
- Gate: `node scripts/check.mjs` → `no fault`, Term list then Cited list at the tail; `list_broken_links` (agent) empty.
- Term relink: `zt-digest term-link -Step relink` changed 1 Card; `-PlanOnly` → cards_changed 0, complete true, cards_refused 0.

## Post-digest Stage 2: illustrate (2026-11-29)

- Backup: `D:\zt\backups\zt-before-blanchflower1998makes-illustrate-2026-11-29.sqlite3` (integrity ok).
- Model levels (`get_model`): `2|b` formal; `3|b` and `6|b` empirical (no Stage 2).
- Formal head illustrated: `blanchflower1998makes/2|b` (职业选择模型). Module: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\blanchflower1998makes-2_b.mjs`.
  - Model Card `**图**` in three parts: 一 · 职业选择顺序 (given → financing → choice → aggregation → equilibrium, solution order by chapter), 二 · 因果结构 (β, f(k), z, i → own-funded and loan-funded entrepreneurs → E, N, w → equilibrium type (1) or (4), with the clearing feedback through $k^*$), 三 · 变化与传导 (Propositions 1–4 and the two hypotheses, each opening its result card).
  - Setting figures: `2|b|a` (population split and declining $w(N)$), `2|b|a|b` (financing flow and the number line $0 \le z < 1$), `2|b|a|c` (three behavioural assumptions, capital on $[0,1]$, the two orderings of $\pi(k)$ in the main text and Appendix A), `2|b|a|d` (density split at the threshold into supply terms of (2) and $N = 1 - E$).
  - The digest's **直觉** sections on `2|b|a`, `|b`, `|c`, `|d` were read and kept. The two 均衡定义 cards (`|e`, `|f`) take an optional figure; none was added.
  - A first version put the symbol $k^*$ into the `2|b|a|c` figure, so check-settings reported a `first` fault (the notation card says $k^*$ is first met in `2|b|a|c|a`). The figure now says 门槛 in words, and the fault is gone.
- Gates: `zt-check --model 2|b --charts` → 5 charts, 0 lint faults, 0 cards without a figure, 0 without a full 直觉; `node scripts/verify.mjs --model 2|b` → 0 lint, 0 render failures, light and dark PNGs (and the three part PNGs) inspected; `check-settings` → all in the setting part, as a dependency tree; `check-model --stage final` → pass, self_sufficient true; `check-network` → clean; `zt-check --model 2|b --skip-shared` → faults 0 (two R20 advisories on the chapter cards, unchanged); rerun of `apply.mjs` → `same` on all five Cards; `list_broken_links` empty.
- `check-premises` reports one hit, unchanged by this pass: `2|b|a|c` names equation (A1), which `2|b|a|2|b|a` derives. The sentence only points to where Appendix A rewrites $\pi(k)$; it is a pointer, not a premise, and stays.

## Final term-link convergence (2026-11-29)

- After Stage 2: `zt-digest term-link -Step relink` changed 0 Cards; `-PlanOnly` → cards_changed 0, complete true, cards_refused 0.

## Claude's explanation cards (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ-all-explain-20261219.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|b` | formal | `2\|b\|c` | 3 | 5 |
| `3\|b` | empirical | `3\|b\|c` | 1 | 6 |
| `6\|b` | empirical | `6\|b\|c` | 1 | 5 |

24 cards in all. Gate: `explain-model.mjs check` 3 models, 24 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `3|b`, `6|b`, `3|b|a|7|b`, `3|b|a|7|c`, `3|b|a|7|d`, `6|b|a|7|b`, `6|b|a|7|c`: the numbers in brackets in the tables were labelled as standard errors. The notes to the tables say that they are t statistics; the cards now say so, and each number was found in brackets in the paper.
- **Corrected:** `6|b|a|7|e`, `6|b`: the standard error was said to be absent and N was the number of employees. Now .0446 and 5,387 (Table D1, panel C).
- **Corrected:** `6|b|a|7|g`: same error. Now .0285 and 15,221 (Table D2, panel C).
