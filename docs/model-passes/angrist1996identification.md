# Post-Digest Model Passes Report: `angrist1996identification`

- Owner: Xingtong Chen
- Generated: 2026-12-25 11:29 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 9 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-organize-20261226.sqlite3`. Scratch: `D:\zt-digest\_post\econ40\angrist1996identification\`.

**Source divisions** (`book.zh.md`): 摘要, §1 引言, §2 经济学中的结构方程模型, §3 工具变量下的因果被估量 (3.1–3.3), §4 比较结构方程框架与潜在结果框架 (4.1–4.3), §5 IV 被估量对关键假设的敏感性 (5.1–5.2), §6 一个应用 (6.1–6.4), §7 结论. No appendix.

**Final top line** (Cards per branch): 1 §1 引言 (4) · 2 §2 (16) · 3 §3 (45) · 4 §4 (13) · 5 §5 (5) · 6 §6 (51) · 7 §7 (2) · 8 术语表 (63) · 9 参考文献 (57). 252 Cards before, 257 after: five new section heads (§2, §3, §5, §6, §7) created as Side Cards and moved onto the top line, so the digest's note chains stay whole as Side chains under them.

**Crossers.** Both digest groups were crossers. Group 1 (§1–§3): its top Card stays as the §1 head; the §2 chain (`1|c|2..1|c|3`) and the SEM Model Card went to the new §2 head; the §3.1, §3.2, §3.3 chains and the RCM Model Card (covers §3 and §5; filed where it starts, §3) went under the new §3 head. Group 2 (§4–§7): its top Card stays as the §4 head with the §4 preamble, 4.1, 4.2, 4.3 and the comparison Model Card; the §5 and §6 notes went to new heads by subsection; the ten §6.2 Findings now stand beside the Table 2 note (`6|c`); the §7 note went under the new §7 head.

**Models after the move:** `2|b` formal (SEM), `3|d` formal (RCM/LATE), `4|e` concept (comparison), `6|f` empirical (draft lottery). No model Card edited.

**Leads** (all `rewrite`): root index, structure Card `1|f`, and the heads `1`–`7`. Corrections a move made false: the `来源` line of the ten §6.2 Findings linked the old group Card (now §4); pointed at the tree root. No source contradictions found.

**Gates.** `check.mjs`: top line as above, "252 Cards before, 257 now", no fault. `zt-check --tree`: no fault. `term-link relink` then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2026-12-26).** Line numbers match the bilingual source of `cited/plan.json`. Retargeted 94 `另见` Links in 35 Cards (§1 lines to `1|c`/`1|c|1`, §2 to `2|a`/`2|a|1`/`2|a|1|a`, §4/§5/§6 preambles to `4|a`/`5|a`/`6|a`), kept 0, without a line number 0. Added 92 `另见` Links to place lines without one in 31 Cards (§3.1–§6.3). Relink: `cards_changed` 0, `complete` true, `cards_refused` 0; `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-illustrate-20261226.sqlite3`. Writes under `D:\zt-digest\_post\econ40\lockrun.mjs` (tag `ill-F1`).

**Heads** (formal Model Cards after Stage 1): `angrist1996identification/2|b` (SEM, dummy endogenous variable) and `angrist1996identification/3|d` (RCM/LATE and sensitivity). Both are econometric models: their Model Card figures take the three parts as order of estimation, causal and selection structure, and the behaviour of the estimator.

**Modules:** `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\angrist1996identification-2_b.mjs`, `...\modules\angrist1996identification-3_d.mjs`.

**Figures (13).**
- `2|b` (4): Model Card (1) six steps from equations (1)–(3) to estimator (6), (2) causal graph Z → D* → D → Y with the ε–ν correlation, (3) formal `plot()` of the OLS and IV limits minus β1 against corr(ε, ν), computed from (1)–(3) with stated values (ν standard normal, var ε = 1, Z Bernoulli 1/2, α0 and α1 fitted to the §6 service rates 19.3% and 35.3%; slider α1, first-stage readout), and a table of the §6 1950-cohort group means in (6) (ratio 0.56%). Setting cards `|a` (structural graph and the three equations), `|a|b` (only channel Z → D → Y, struck direct path, table of the zero moments), `|a|c` (number line, cov(D, Z) ≠ 0).
- `3|d` (9): Model Card (1) six steps from potential outcomes to Propositions 1–3, (2) causal graph of assignment, compliance type, treatment and outcome with the excluded direct path, (3) two formal plots with the paper's §6.3–6.4 numbers: bias E[H]/first stage from (15) (E[H] = 0.19‰ slider, point at 0.1362 → 1.4‰ against the 1.5‰ estimate), and the complier-effect band 5.6‰ ± λ·gap from (17) (gap slider, λ = 0.33 → 4.2‰ to 7.0‰). Setting cards `|a`, `|a|b`, `|a|d`, `|a|e`, `|a|g` (bars of the §6 service rates), `|a|h` (2×2 type table), `|a|i` (parallel-lines plot, 示意). The digest's hand-written svg of Table 1 in `|a|1|b|b` was rebuilt with the kit (`table()`), same message.

**直觉.** No new section: the digest's 直觉 in every setting, assumption and 定义 Card (3 in `2|b`; 7 settings and 4 定义 in `3|d`) was read and kept.

**Gates.** `zt-check --model <head> --charts`: `2|b` 4 charts in 12 Cards, `3|d` 9 charts in 37 Cards; 0 lint faults, 0 Cards without a figure, 0 without a full 直觉 in both. `verify.mjs --model`: 0 lint faults, 0 render failures, light and dark, for both heads. `qa-box.mjs --key angrist1996identification`: 0/13 charts faulty. `term-link relink`, then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0. `check-settings.mjs`: `settings: all in the setting part` for both heads (`3|d` keeps its earlier balance advice on `H|a`). `check-premises.mjs`: hits only in text outside the charts, unchanged by this pass.

## Claude's explanation cards (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-explain-20261226.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|b` | formal | `2\|b\|c` | 5 | 0 |
| `3\|d` | formal | `3\|d\|c` | 12 | 1 |
| `4\|e` | concept | `4\|e\|b` | 0 | 2 |
| `6\|f` | empirical | `6\|f\|c` | 1 | 4 |

29 cards in all. Gate: `explain-model.mjs check` 4 models, 29 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `6|f|a|3|a`: 变体规格只把结果换成自杀率，方法与基准规格相同，在基准规格的解读卡中说明
- `6|f|a|3|b`: 变体规格只把队列换成 1951 年，方法与基准规格相同，在基准规格的解读卡中说明
- `6|f|a|3|c`: 变体规格只换结果与队列，方法与基准规格相同，在基准规格的解读卡中说明
- `3|d|a`: 设定总卡只列记号与四类人群，没有展示式；各条假设另有解读卡
- `3|d|a|b`: SUTVA 没有展示式，其作用在直觉卡与定义 3 的解读卡中说明
- `4|e|a`: 设定卡只列两套表述与四类人群，没有展示式；两张机制卡另有解读卡

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **The paper's own statement, note added:** `6|f|a|4|d`: the text says .56% is about a 25% rise in the death probability "given average mortality rates around 7%"; the log called 7% an OCR misreading of 2%, but the printed PDF page 453 reads 7%. With Table 2 death probabilities near .02, .0056/.02 is about 28%, so 2% is the consistent base. The card keeps the paper's wording and its note now reads that the base should be about 2% and that the print says 7% (原文如此). The same point in `6|c|a` (it called 7% a possible print or scan error) now says the print reads 7% (p. 453), probably the authors' slip; Claude's 解读 of `6|f|a|4|d` (draft 027), which called it a text-recognition error, now calls it the paper's own slip.
- **Left as it is:** `3|d|a|2` (stale.json): the chapter card names 假设 5 for the monotonicity assumption; 假设 5 is the model's monotonicity card `3|d|a|h`, so the number is right; the scan matched the card's links to 假设 3 and 假设 6, which name other assumptions in the same card.
- **Left as it is:** scan2 ratio entries `6|f|a|4|b`, `6|f|a|4|c`, `6|f|a|4|d`, `6|f|a|4|e`, `6|f|a|4|f`, `6|f|a|4|i`, `6|f|a|4|k`: every value and standard error matches Table 2 (PDF p. 453, standard errors in parentheses); the word 显著 occurs only in 显著性：表中没有标星 or 未达常规显著性水平, so no card calls an estimate significant.
