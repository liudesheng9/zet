# Post-Digest Model Passes Report: `laporta2002investor`

- Owner: Xingtong Chen
- Generated: 2026-12-28 06:24 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=1 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 9 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-organize-20261228.sqlite3`. Scratch: `D:\zt-digest\_post\helium40\laporta2002investor\`.

**Source divisions** (`book.zh.md`): 摘要 (with the unnumbered introduction), I. 一个简单模型 (the heading "结果 4：" inside it is an OCR heading, not a division), II. 数据 (A. 样本构建), III. 关于投资者保护与估值的初步结果, IV. 回归分析 (Tables III and IV in the text), V. 结果的稳健性, VI. 结论; Tables V and VI are printed after the conclusion and go with §V, which discusses them. No appendix.

**Final top line** (Cards per branch): 1 摘要与引言 (4) · 2 §I (25, with the formal Model Card) · 3 §II (61, with the empirical Model Card) · 4 §III (5) · 5 §IV (16) · 6 §V (13) · 7 §VI (2) · 8 术语表 (41) · 9 参考文献 (42). 206 Cards before, 210 after: four new heads (摘要与引言, §I, §III, §VI).

**Crossers.** All three digest groups crossed divisions. Group 1 (摘要–§II.A): head became the §II lead (most notes); the abstract notes and the structure Card went to a new 摘要与引言 head, the §I notes and the formal Model Card to a new §I head; the §II.A chain stays under §II as subsection A. Group 2 (§III–§IV): head became the §IV lead; the §III note with its three Findings went to a new §III head. Group 3 (§V–§VI): head became the §V lead; the §VI note went to a new head. Every Finding now stands beside the note that reports it (Table II Findings at `4|a`, Table III Findings at `5|e|1` and `5|e|2`, §V Findings at `6|a`–`6|a|3`).

**Models after the move:** `2|b` formal (静态掏空最优化模型, §I), `3|b` empirical (27 国 539 家企业的跨国检验, starts with the §II data). No model Card edited.

**Leads** (all `rewrite`): root index, structure Card `1|b`, heads `1`–`7` (`3`, `5`, `6` were digest group summaries; `1`, `2`, `4`, `7` new). Corrections a move made false: 19 Finding `来源` lines linked old group Cards, now the tree root. No source contradictions found (Table II and III numbers checked against the text).

**Gates.** `check.mjs`: top line as above, "206 Cards before, 210 now", no fault. `zt-check --tree`: no fault (under the lock, after "changing read view" retries). `term-link relink` then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2026-12-28).** Line numbers match the bilingual source of `cited/plan.json` (file 5415). Map: section Cards, subsection A for §II, the Table V and VI notes for the end tables. Retargeted 112 `另见` Links in 37 Cards, kept 0, already right 8–16, without a line number 0. No place line lacked a `另见` Link (addlink plan: 0 lines). Relink: `cards_changed` 0, `complete` true, `cards_refused` 0; `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-illustrate-20261228.sqlite3`. Head: `laporta2002investor/2|b` (formal). Module: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\laporta2002investor-2_b.mjs`.

**Figures (5).** Model Card: three parts (一 决策与求解顺序: five stages and the three parties; 二 因果结构: $k$, $\alpha$, $R$ through the two sides of the first-order condition to $s^*$ and $q=(1-s^*)R$; 三 比较静态: two axis charts computed from the paper's quadratic case (15) $c=\tfrac12ks^2$ on the interior domain, the first-order condition $ks=1-\alpha$ with $k$ and $\alpha$ sliders and read-outs of $s^*$ and $q/R$, and $q/R=1-(1-\alpha)/k$ against $\alpha$ for $k=1.5$ and $k=3$ (H1, H2, H4); five panels of results 1–4). Setting cards: `|a` (where one unit of profit goes, split bars, 示意), `|a|b` (sign conditions on the marginal theft cost, two curves, 示意), `|a|c` (the return $R$ split into $q$ and $s^*R$, 示意), `|a|d` (criterion: $c_s(k,s)$ against $1-\alpha$, crossing at $s^*$, 示意).

**直觉.** 0 written: the digest's 直觉 on `|a`, `|a|b`, `|a|c` were right and complete and stay unchanged.

**Gates.** `zt-check --model … --charts`: 5 charts in 20 cards, 0 lint faults, 0 without a figure, 0 without a full 直觉. `verify.mjs --model`: 0 lint faults, 0 render failures (light and dark, every part looked at). `qa-box.mjs --key`: 0/5 charts faulty. `term-link relink` then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0. `check-settings.mjs`: all in the setting part.

## Claude's explanation cards (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-explain-20261228.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|b` | formal | `2\|b\|c` | 8 | 0 |
| `3\|b` | empirical | `3\|b\|d` | 1 | 5 |

16 cards in all. Gate: `explain-model.mjs check` 2 models, 16 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `2|b|a|b`: advice item; the assumption has no display, and its sign conditions are read in the cards on 2|b|a|d, 2|b|a|1|a and 2|b|a|2|a
- `3|b|a|3|a`: advice item; Table III column 2 variant, its estimates are read in the cards on 3|b|a|4|c and 3|b|a|6|b
- `3|b|a|3|a|a`: advice item; Table V A2 variant of the demeaned-ownership design read in the card on 3|b|a|7|c
- `3|b|a|3|b`: advice item; Table III column 3 variant, same form as the base spec with AD in place of Common
- `3|b|a|3|b|a`: advice item; Table III column 4 variant, its estimates are read in the card on 3|b|a|5|g
- `3|b|a|3|b|a|a`: advice item; Table V A4 variant of the demeaned-ownership design read in the card on 3|b|a|7|c
- `3|b|a|3|c`: advice item; Table IV column 1 variant, industry adjustment is read in the card on 3|b|a|6|b
- `3|b|a|3|c|a`: advice item; Table IV column 2 variant, its estimates are read in the card on 3|b|a|6|b
- `3|b|a|3|c|a|a`: advice item; Table V B2 variant, its estimates are read in the card on 3|b|a|7|c
- `3|b|a|3|c|b`: advice item; Table IV column 3 variant, same form as 3|b|a|3|c with AD in place of Common
- `3|b|a|3|c|b|a`: advice item; Table IV column 4 variant of the industry-adjusted interaction design read in the card on 3|b|a|6|b
- `3|b|a|3|c|b|a|a`: advice item; Table V B4 variant of the demeaned-ownership design read in the card on 3|b|a|7|c

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **The paper's own statement, note added:** `3|b|a|5|g`: the text (section on Table III) says Tobin's q rises by about 0.05 (AD=2) and 0.03 (AD=4) when cash-flow rights go from 20% to 30%; Table III column (4) gives 0.1×(0.5228−0.1023×AD) ≈ 0.032 and 0.011. The card keeps the paper's figures and now adds the recomputation with "原文如此". Claude's draft 014 already states the same check.
- **The paper's own statement, note added:** `3|b|a|5|c`: Table III column (2) marks Common law 0.2848 (0.1472) with ** (5% in this table's reversed star convention), although 0.2848/0.1472 ≈ 1.93 is just below 1.96. The card keeps the paper's 5% and adds the ratio with "原文如此". The neighbouring 0.2552*** (10%) and 0.5228** (ratio 1.95) are consistent enough to need no note.
- **Left as it is:** the 11 scan2 ratio entries (all |value/se| between 1.5 and 2.3, none below 1): each card's significance follows the table's stars, which mean * 1%, ** 5%, *** 10% in this paper.
