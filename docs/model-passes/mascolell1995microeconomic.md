# Post-Digest Model Passes Report: `mascolell1995microeconomic`

- Owner: Xingtong Chen
- Generated: 2026-12-01 15:15 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=False |
| Step 7a Gate Triage (`S7`) | `escalate` | reasons=['fold_candidates'] |
| Step 7b Stage 4 Import | `skipped_escalated` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `skipped_escalated` | pairs=0, same_true=0, synced_terms=0 / 0 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Escalations / Handoffs (`post_digest_handoff.json`)

- `{"key": "mascolell1995microeconomic", "stage": "post-triage", "route": "escalate", "reasons": ["fold_candidates"], "fold_groups": [["mascolell1995microeconomic/15|b", "mascolell1995microeconomic/258|b"]], "hygiene_heads": [], "escalated_heads": [], "faults": {}, "premises_advisory": {}, "canonical_provenance": {"model_map_option": true, "allocated_json": true}, "skipped_concept_heads": []}`
- `{"key": "mascolell1995microeconomic", "stage": "post-triage", "route": "escalate", "reasons": ["fold_candidates"], "fold_groups": [["mascolell1995microeconomic/15|b", "mascolell1995microeconomic/258|b"]], "hygiene_heads": [], "escalated_heads": [], "faults": {}, "premises_advisory": {}, "canonical_provenance": {"model_map_option": true, "allocated_json": true}, "skipped_concept_heads": []}`

The addresses above are from before the Stage 1 organize of 2026-12-01. After it, `15|b` (古典偏好、效用最大化与支出对偶模型) is `3|d|b|b` and `258|b` (数学附录：约束最优化、包络定理与线性规划对偶) is `8|k|b`.

## Stage 1: Literature organize (`zt-literature-organize`), 2026-12-01

Run on the live box (`D:\zt`) on the owner's request (`/zt-post-digest`, organize only: "reorganize based on the book's natural structure, natural structure of the idea"). Stage 2 (`zt-model-illustrate`) was not run. The tree was not locked. The digest run report has `complete: false` only because of two figures that the source leaves unlabeled (`quality_reason: content_gaps`); every other layer is done. Backup: `D:\zt\backups\zt-before-mascolell1995microeconomic-organize.sqlite3` (`zt-digest backup`, integrity ok).

### Shape

The digest left 264 group Cards on the top line, one per digest group, and ended with the Term list (`/265`) and the Cited list (`/266`). The tree now follows the book's own division at four levels: Part → chapter → section → subsection.

| Top Card | Division | Cards |
|---|---|---:|
| `/1` | 出版信息与目录 | 4 |
| `/2` | 前言 | 7 |
| `/3` | 第一部分 个体决策 (第 1–6 章) | 784 |
| `/4` | 第二部分 博弈论 (第 7–9 章) | 324 |
| `/5` | 第三部分 市场均衡与市场失灵 (第 10–14 章) | 894 |
| `/6` | 第四部分 一般均衡 (第 15–20 章) | 1,130 |
| `/7` | 第五部分 福利经济学与激励 (第 21–23 章) | 491 |
| `/8` | 数学附录 (M.A–M.N) | 190 |
| `/9` | 术语表 | 1,278 |
| `/10` | 参考文献 | 381 |

Parts are top Cards because each MWG Part has an introduction of its own (the digest groups 第一–第五部分导言), and the Parts are the book's main division of ideas. This differs from earlier books, where the Parts yielded to the chapters, and the call could go the other way. Each chapter is a Side branch of its Part, each section of its chapter, and each subsection of its section. A chapter appendix stays with its chapter as its last section. The root index lists the Parts as `##` headings with their 23 chapters, then the appendix, the Term list and the Cited list.

### Crossers settled

- 1.A/1.B, 2.A–2.D, 7.A/7.B, 15.A/15.B, 18.A/18.B, 19.A/19.B, 22.A/22.B: the X.A card moved out of the X.B chain and became the chapter's first section. Group 2.A–2.D was split into 2.A, 2.B, 2.C and 2.D.
- Group 3.H + 3.I: the 3.I chain (12 Cards) and its model `价格变动的货币度量福利与无谓损失模型` became section 3.I (`3|d|i`), and 3.H keeps its own Cards. The first move took only the chain's first Card, so a second move reattached the other 11.
- Part Five intro + 21.A: the 21.A card became chapter 21's head. 数学附录 intro + M.A: M.A became the appendix's first section.
- Single cards filed in the next section went back to their own section: §1.C note 5, §11.C note 11, §14.C note 22, §17.G note 57, the §21.D multidimensional-median card, §23.F note 54, and figure 15.B.14.
- Model Cards stayed whole, filed under the group where they start (65 models).

### Summary leads

84 divisions with subdivisions got a summary lead (title `<source name>：<main claim>`, one or two paragraphs, `小节索引：`, `在全书中的位置：`, `来源：`). The text was drafted by five subagents from the subdivision heads and written by `leads.mjs`:

- **demote (78):** 23 chapters and 55 sections or subsections got a new summary Card. The old head became its first subdivision and was retitled.
- **rewrite (6):** the five Part heads and the 数学附录 head.

Seven old heads that had described moved material got corrected bodies. Twelve "上接" Links that `leads.mjs` resolved to a chapter summary were pointed back at the X.A section they named. Twelve titles lost their `第 N 组：` prefix, and ten unlabeled section heads got their source label (1.A, 2.A, 2.C, 2.D, 3.I, 7.A, 15.A, 18.A, 19.A, 22.A). The tree grew from 5,406 to 5,484 Cards (+78 summary Cards).

### Method note

A batch renames at most 2,000 Cards, so the Term and Cited lists were parked under `/1` while the moves ran. Then each division was built from the tail, parked, and returned with `after`. Both lists went back to the tail as the last two top Cards (owner rule: they always sit at the tail). Moving the Term list rewrites 57,969 Term links, which takes longer than the 240 s limit of `zt-digest call`, so that move went through the `zt` MCP `apply_batch` directly.

### Gates

- `zt-check --tree mascolell1995microeconomic`: no fault; the top line ends 术语表 then 参考文献.
- `check.mjs`: no fault.
- `list_broken_links`: empty.
- `term-relink.ps1`: 30 Cards, 96 links added, 0 refused. `term-link -Step relink -PlanOnly`: `cards_changed 0`, `complete true`, `cards_refused 0`.

### Stage 2

Not run (the owner asked for organize only). The formal Model Cards now sit on final addresses for `zt-model-illustrate`.

## Claude's explanation cards (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ-all-explain-20261219.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `3\|b\|b\|c` | formal | `3\|b\|b\|c\|c` | 4 | 4 |
| `3\|c\|b\|b` | formal | `3\|c\|b\|b\|c` | 9 | 1 |
| `3\|d\|b\|b` | formal | `3\|d\|b\|b\|c` | 11 | 3 |
| `3\|d\|h\|a\|b` | formal | `3\|d\|h\|a\|b\|c` | 5 | 1 |
| `3\|d\|i\|a` | formal | `3\|d\|i\|a\|c` | 8 | 3 |
| `3\|e\|b\|b` | formal | `3\|e\|b\|b\|c` | 12 | 5 |
| `3\|f\|b\|a\|b` | formal | `3\|f\|b\|a\|b\|c` | 8 | 6 |
| `3\|f\|h\|a\|b` | formal | `3\|f\|h\|a\|b\|c` | 4 | 5 |
| `3\|g\|b\|a\|b` | formal | `3\|g\|b\|a\|b\|c` | 10 | 4 |
| `3\|g\|c\|a\|b` | formal | `3\|g\|c\|a\|b\|c` | 7 | 7 |
| `3\|g\|d\|a\|b` | formal | `3\|g\|d\|a\|b\|c` | 6 | 1 |
| `3\|g\|e\|b` | formal | `3\|g\|e\|b\|c` | 7 | 2 |
| `4\|b\|c\|b` | formal | `4\|b\|c\|b\|c` | 1 | 3 |
| `4\|c\|a\|b` | formal | `4\|c\|a\|b\|c` | 4 | 8 |
| `4\|c\|e\|b` | formal | `4\|c\|e\|b\|c` | 3 | 2 |
| `4\|d\|b\|a\|b` | formal | `4\|d\|b\|a\|b\|c` | 0 | 5 |
| `4\|d\|c\|a\|b` | formal | `4\|d\|c\|a\|b\|c` | 4 | 6 |
| `4\|d\|e\|b` | formal | `4\|d\|e\|b\|c` | 2 | 0 |
| `5\|b\|b\|a\|b` | formal | `5\|b\|b\|a\|b\|b` | 4 | 2 |
| `5\|b\|c\|a\|b` | formal | `5\|b\|c\|a\|b\|c` | 13 | 0 |
| `5\|c\|b\|a\|b` | formal | `5\|c\|b\|a\|b\|c` | 7 | 2 |
| `5\|c\|c\|a\|b` | formal | `5\|c\|c\|a\|b\|c` | 7 | 0 |
| `5\|c\|d\|a\|b` | formal | `5\|c\|d\|a\|b\|c` | 6 | 2 |
| `5\|c\|e\|a\|b` | formal | `5\|c\|e\|a\|b\|c` | 2 | 5 |
| `5\|d\|b\|b` | formal | `5\|d\|b\|b\|c` | 4 | 1 |
| `5\|d\|c\|a\|b` | formal | `5\|d\|c\|a\|b\|c` | 4 | 6 |
| `5\|d\|d\|b` | formal | `5\|d\|d\|b\|c` | 3 | 10 |
| `5\|d\|e\|a\|b` | formal | `5\|d\|e\|a\|b\|c` | 4 | 3 |
| `5\|d\|g\|b` | formal | `5\|d\|g\|b\|c` | 3 | 6 |
| `5\|e\|b\|a\|b` | formal | `5\|e\|b\|a\|b\|c` | 5 | 4 |
| `5\|e\|c\|a\|b` | formal | `5\|e\|c\|a\|b\|c` | 4 | 8 |
| `5\|e\|d\|a\|b` | formal | `5\|e\|d\|a\|b\|c` | 2 | 9 |
| `5\|f\|b\|a\|b` | formal | `5\|f\|b\|a\|b\|c` | 7 | 2 |
| `5\|f\|c\|a\|b` | formal | `5\|f\|c\|a\|b\|c` | 7 | 5 |
| `5\|f\|d\|b` | formal | `5\|f\|d\|b\|c` | 0 | 3 |
| `6\|b` | concept | `6\|b\|b` | 0 | 1 |
| `6\|c\|b\|b` | formal | `6\|c\|b\|b\|c` | 9 | 6 |
| `6\|d\|b\|a\|b` | formal | `6\|d\|b\|a\|b\|c` | 9 | 9 |
| `6\|d\|g\|a\|b` | formal | `6\|d\|g\|a\|b\|c` | 5 | 3 |
| `6\|e\|b\|a\|b` | formal | `6\|e\|b\|a\|b\|c` | 12 | 6 |
| `6\|e\|d\|a\|b` | formal | `6\|e\|d\|a\|b\|c` | 9 | 3 |
| `6\|e\|e\|b` | formal | `6\|e\|e\|b\|c` | 7 | 1 |
| `6\|e\|f\|a\|b` | formal | `6\|e\|f\|a\|b\|c` | 2 | 7 |
| `6\|e\|h\|a\|b` | formal | `6\|e\|h\|a\|b\|c` | 3 | 8 |
| `6\|f\|b\|b` | formal | `6\|f\|b\|b\|c` | 4 | 4 |
| `6\|f\|c\|b` | formal | `6\|f\|c\|b\|c` | 5 | 5 |
| `6\|f\|d\|b` | formal | `6\|f\|d\|b\|c` | 5 | 4 |
| `6\|f\|f\|a\|b` | formal | `6\|f\|f\|a\|b\|c` | 7 | 2 |
| `6\|g\|b\|b` | formal | `6\|g\|b\|b\|c` | 7 | 5 |
| `6\|g\|f\|b` | formal | `6\|g\|f\|b\|c` | 3 | 5 |
| `6\|g\|h\|a\|b` | formal | `6\|g\|h\|a\|b\|c` | 3 | 7 |
| `6\|h\|b\|b` | formal | `6\|h\|b\|b\|c` | 7 | 3 |
| `6\|h\|d\|a\|b` | formal | `6\|h\|d\|a\|b\|c` | 13 | 9 |
| `6\|h\|f\|a\|b` | formal | `6\|h\|f\|a\|b\|c` | 4 | 7 |
| `6\|h\|h\|a\|b` | formal | `6\|h\|h\|a\|b\|c` | 3 | 9 |
| `7\|b\|b\|b` | formal | `7\|b\|b\|b\|c` | 6 | 8 |
| `7\|c\|b\|b` | formal | `7\|c\|b\|b\|c` | 10 | 7 |
| `7\|c\|e\|b` | formal | `7\|c\|e\|b\|c` | 2 | 7 |
| `7\|d\|b\|b` | formal | `7\|d\|b\|b\|c` | 10 | 8 |
| `7\|d\|d\|a\|b` | formal | `7\|d\|d\|a\|b\|c` | 8 | 1 |
| `7\|d\|e\|b` | formal | `7\|d\|e\|b\|c` | 6 | 3 |
| `7\|d\|g\|b` | formal | `7\|d\|g\|b\|c` | 1 | 10 |
| `8\|h\|b` | formal | `8\|h\|b\|c` | 1 | 6 |
| `8\|k\|b` | formal | `8\|k\|b\|c` | 14 | 6 |
| `8\|o\|b` | formal | `8\|o\|b\|c` | 5 | 1 |

727 cards in all. Gate: `explain-model.mjs check` 65 models, 727 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: broken: {"label":null,"line":"跨书关联：对应 [[thompson1914calculus/36|f]]：汤普森以交叉偏导相等判别可积性，本模型表现为斯卢茨基对称。","reason":"missing","source":"mascolell1995microeconomic/3|d|h|a|b","t); term links converged: yes.

Parts without a card, with the reason:

- `3|d|b|b|a`: restates the budget set B_{p,w}, explained under mascolell1995microeconomic/3|c|b|b|a
- `6|d|g|a|b|a|b`: restates the price equilibrium with transfers of definition 16.B.4 without a new equation; explained under mascolell1995microeconomic/6|d|b|a|b|a|e
- `6|e|b|a|b|a`: bookkeeping: the display only lists the components of an allocation (x, y)
- `6|e|f|a|b|a|b`: restates Definition 17.B.1, explained under mascolell1995microeconomic/6|e|b|a|b|a|b; no display

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `3|c|b|b|a|2|c`: alpha p.x = alpha w was called the compensating wealth change; it is the compensated wealth level (the change is (alpha-1)w). Section 2.F.
- **Corrected:** `5|b|c|a|b|a|2|a`: in (10.D.2) the first constraint read (x_1,...,x_I) >= bullet, an OCR error; it now reads >= 0, as on book page 326. The same was corrected in `5|b|c|a|b|a|2|a|a` and `5|b|d|a|1`.
- **Corrected:** `5|b|c|a|b|a|d|a`: the card gave a case pi(p) < 0, which cannot occur because c(0) = 0. It now says that a price at which only q = 0 is optimal has pi(p) = 0 and Q(p) = {0}. The false third branch of Q(p) was also removed from the term card `9|if`. Definition 10.F.1 and the text after it.
- **Corrected:** `4|d|e|b|a|1|a`: the card said that the first proposer always gets the larger share. It now limits this to odd T and to the limit, with the T = 2 case, where player 1 gets (1-delta)v, as the exception. Example 9.AA.1.
- **Corrected:** `5|e|d|a|b|a|1|c|a`: the broken theta_H had already been repaired in the live card when it was checked; nothing was left to change.
- **Corrected:** 25 result cards under `5|f|b`, `5|f|c`, `6|e|d|a|b` and `7|b|b|b`: the line 出处与力度 gave only the chapter number (命题 14, 引理 14, 命题 17, 命题 21). The full numbers are restored from the book: 14.B.1-14.B.3, Lemma 14.B.1, 14.C.1-14.C.3, Lemmas 14.C.1-14.C.4, 17.D.1-17.D.5, 17.G.1-17.G.3, 21.B.1, 21.C.1, 21.D.1-21.D.2, 21.E.1-21.E.2.
- **Corrected:** `6|e|d|a|b|a|4|b|a`: homogeneity of degree zero was cited as Proposition 17.B.2(iii), in two places; it is 17.B.2(ii), and (iii) is Walras' law.
- **Corrected:** `6|e|d|a|b|a|4|b|b`: in note 53 of chapter 17 the two parameter values were interchanged in the assumption, the homotopy and the derivative. The book is right: OCR lost the double bar of the value after the shock (book page 619). The card now assumes that excess demand after the shock is the lower one, which agrees with its conclusion. The same was corrected in `6|e|g|a|3|a`. The lost double bar of the new equilibrium price was corrected in `6|e|g|b`, and `6|e|g|a|4` no longer says that the book misprints it.
- **Corrected:** `6|g|h|a|b|a|3|a|b`: in Example 19.H.4 the third price read 3/4, an OCR error; the book prints 3/2 (book page 723). Corrected in the title and the text, in the list of `6|g|h|a|b` and in `6|g|h|c|a|3|a`. The book's own prices for the first two cases, 1 and 1/2, are half of what the total endowment 2 of Example 19.H.2 gives (2 and 1); a note says so. Claude's card on `6|g|h|a|b|a|3|a` said that all three prices were halved and was corrected.
- **Corrected:** `6|g|h|a|b`: the results table gave the strength of `6|g|h|a|b|a|3|b` as sufficient; it now says existence, as the result card does.
- **Corrected:** `7|d|b|b|a|5|c`: the card said that the impossibility for I = 2 extends to I > 2. Exercise 23.C.10(b) states the opposite for quadratic valuations, I = 3 and any I > 2. The card now says so.
- **Corrected:** `7|d|e|b|a|g`: the intuition said that the type must rise by more than the inverse hazard rate falls. It now says that the type must rise by at least as much as (1-Phi)/phi rises, which holds automatically when that ratio falls. The card also called the condition the monotone hazard rate condition; it now says that a nondecreasing hazard rate is sufficient for it. Section 23.F.
- **Corrected:** `7|b|b|b|a|1|a`: symmetry was said to reduce the information to the difference between the two counts. Symmetry alone gives the pair of counts; the card now shows what neutrality and positive responsiveness add. Proof of Proposition 21.B.1.
- **Corrected:** `6|e|f|a|b`: the list gave the argument for Proposition 17.F.3 with z_l(p) > z_l(p'). Lowering the other prices lowers z_l, so it now reads <, as the argument card already does. The book prints the wrong direction itself (book page 613). The same derivation was corrected in the term card `9|acq`.
- **The paper's own statement, note added:** `3|f|b|a|b|a|3|a|b`: Example 5.C.1 prints alpha+beta outside the bracket of the supply function; solving (5.C.7) puts it inside. Noted also in `3|f|c|b|a|4|b|1`; the term card `9|qc` now gives the right formula with the remark.
- **The paper's own statement, note added:** `3|f|h|a|b|a|2|c`: the book says that c is producible if and only if the series converges. The 'only if' part needs c >> 0, because c = 0 is always producible. Noted also in `3|f|h|b|a|2`.
- **The paper's own statement, note added:** `5|d|e|a|b|a|1|a|c`: Example 12.E.2 refers to the Bertrand model of Section 10.C; the model is in Section 12.C. The card gives 12.C and reports the misprint.
- **The paper's own statement, note added:** `6|d|g|a|b|a|d|a`: the wealth sum in Definition 16.G.1 subtracts p_1 z* from total consumer spending. By market clearing the sum equals that spending, so z* is subtracted once too often. Noted also in `6|d|g|a|a|4`.
- **The paper's own statement, note added:** `5|f|c|a|b|a|b`: the book states g_theta < 0 for all e; with g(0,theta) = 0 it is zero at e = 0.
- **The paper's own statement, note added:** `6|c|b|b|a|3|a`: the book says that a larger endowment must move the price of that factor in the opposite direction. Concavity excludes only a rise; in the 2x2 model with diversified production the price does not move. Noted also in `6|c|d|a|4`; the term card `9|abe` now says 'does not raise'.
- **The paper's own statement, note added:** `5|f|c|a|b|a|4|a`: the pricing and regulation examples have the form of (14.C.10), but not the sign conditions stated with it (pi_i' < 0 in both, g_theta > 0 in regulation). The argument card `5|f|c|a|b|a|4|a|a` said 'strictly equivalent' and now says 'of the same form'.
- **The paper's own statement, note added:** `6|f|c|b|b`: note 11 of chapter 18 does call money the Giffen good. With the definition of Section 2.E, at fixed wealth, the Giffen good in Figure 18.C.2 is the consumption good: its demand falls back from b'' to b' while its price falls. Noted also in `6|f|c|b|a|2|a|a` and `6|f|c|a|3`.
- **The paper's own statement, note added:** `7|d|b|b|a|3|b`: the book calls the 'if' part of Corollary 23.C.1 immediate. With indifference it also needs the dictator's ties to be broken without regard to the reports of the others.
- **The paper's own statement, note added:** `7|d|g|b|a|1|b|b`: the book claims that always announcing theta_H is a second equilibrium of Example 23.AA.1. Announcing theta_L gives the larger expected transfer, so it is not an equilibrium; the card now attributes the claim and gives the comparison.
- **The paper's own statement, note added:** `8|k|b|a|c`: the English text also says that for M >= N there is generally no point satisfying all constraints (book page 956), so it is no translation error. The statement holds for M > N; with M = N there can be isolated solutions. Noted also in `8|l|a|a`.
- **The paper's own statement, note added:** `7|b|b|b|a|c`: the book says that positive responsiveness is stronger than the Paretian property. That holds only together with neutrality: F = 1 everywhere is positively responsive and not Paretian. Noted also in `7|b|b|a|2`; the term cards `9|ann` and `9|aoo` were reworded.
- **Left as it is:** `3|e|b|b|a|3|b`: (4.C.8) prints S_i(p, alpha w) for S_i(p, alpha_i w), in the book itself (book page 114). A trivial slip; the formula stays as printed, without a note.
- **Left as it is:** `3|d|i|a|a|2|a`: (3.I.6) prints t h_1(p^1, u) for t h_1(p^1, u^0), in the book itself (book page 85). A trivial slip; the sentence of the card already has u^0.
