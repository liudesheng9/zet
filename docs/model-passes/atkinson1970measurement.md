# Post-Digest Model Passes Report: `atkinson1970measurement`

- Owner: Xingtong Chen
- Generated: 2026-12-25 11:29 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=False |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=1 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 6 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-organize-20261226.sqlite3`. Work folder `D:\zt-digest\_post\econ40\atkinson1970measurement\`.

**Source divisions** (`book.zh.md`): §1 引言, §2 分布的排序, §3 完全排序与均等分布等价收入, §4 不平等的具体度量 (subsections 传统汇总统计量, 社会福利函数方法), §5 一个例证 (with Table I), §6 结语. The paper has no appendix.

**Final top line** (Cards per branch): `1` §1 引言 (47, holds the formal model `1|d` and the structure Card `1|e`) · `2` §2 分布的排序 (7) · `3` §3 完全排序与均等分布等价收入 (10) · `4` §4 不平等的具体度量 (10) · `5` §5 一个例证 (54, holds the illustration model `5|b`) · `6` §6 结语 (1) · `7` 术语表 (41) · `8` 参考文献 (17). 185 Cards before, 188 after (three new section Cards).

**Crossers.** The digest had two groups. Group 1 (`1`) held §1–§3: its note chain was cut at the §2 and §3 boundaries. The §2 chain (`1|c|2..1|c|4`) and the §3 chain (`1|c|5..1|c|9`) became Side branches of two new section Cards `2` and `3`. Group 2 (old `2`) held §4–§6: the §4 chain (`2|a..2|a|4`, 传统汇总统计量) and `2|a|5` (社会福利函数方法) went under a new §4 Card as its two subsections `4|a` and `4|b`. The §6 note `2|a|9` became the top Card `6`. Old `2` kept §5 with its chain, its model and its findings, so the findings' `来源：[[…/5]] §5` lines stay true. Footnote 9 (`2|a|a`) belongs to §3 (its marker stands in the absolute-inequality-aversion passage) and moved beside that note (`3|a|4|a`). The 14 findings moved beside the notes that report them: three beside `5|a` (Lorenz crossings, traditional measures), four beside `5|a|1` (US and Mexico $I$, Figure 6), seven beside `5|a|2` (rankings against $\epsilon$, Figure 7). Model `1|d` (formal, §1–§5) stays whole under §1, where its welfare function (1) starts. Model `5|b` stays whole under §5.

**Leads.** All `rewrite` (no demote): `1` (old group summary of §1–§3, now §1), `2`, `3`, `4` (new Cards, `4` with a 小节索引 of its two subsections), `5` (old group summary of §4–§6, now §5). `6` got the title prefix `6. `. The root index and the structure Card `1|e` were rewritten to the six sections. Sentences made false by the moves were corrected in `3|a|4|a`, `4|a`, `4|a|1`, `4|a|b`, `4|b` (they named "第 1 组" or linked the old group Card for §2/§3).

**Source corrections.** None needed. The Cards read checked against the source agreed with it.

**Gates.** `check.mjs`: top line as above, "185 Cards before, 188 now", no fault. `zt-check --tree atkinson1970measurement`: no fault. `term-link relink`, then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2026-12-26).** Line numbers match the bilingual source of `cited/plan.json` (scholar file 5679). Map: §1→`1`, §2→`2`, §3→`3`, §4→`4`, 传统汇总统计量→`4|a`, 社会福利函数方法→`4|b`, §5→`5`, §6 and 致谢→`6`. 42 place lines retargeted, 16 already right (kept), 0 without a line number. 14 Cards edited. 2 place lines without a `另见` Link (致谢, lines 559 and 561) got one to `6`. Relink and `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0. `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-illustrate-20261226.sqlite3`. Head: `atkinson1970measurement/1|d` (formal). Module: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\atkinson1970measurement-1_d.mjs`.

**Figures: 7.** Model Card (three parts): the order of the comparison (partial ordering of chapter 1, index $I$ of chapter 2, the conventional statistics of chapter 3, the parameter $\epsilon$ of chapter 4); the causal structure from $f(y)$ and $U(y)$ through $W$, condition (2) and $y_{\rm EDE}$ to $I$ and the ranking; and an exact axis chart of $I_A(\epsilon)$ and $I_B(\epsilon)$ for two stated three-group distributions whose Lorenz curves cross (the ranking flips at $\epsilon\approx 2.25$, with an $\epsilon$ slider), beside their Lorenz curves. Setting cards: `|a` (welfare functional (1) and two schematic densities), `|a|b` (support $[0,\bar y]$ and the $C^2$ requirement), `|a|c` (allowed and excluded shapes of $U$, schematic), `|a|d` (proportional shift, stated example 1, 3 and 2, 6). Definition cards: `|a|e` (Pareto Lorenz curve with an $\alpha$ slider, example), `|a|f` ($y_{\rm EDE}$ on the CRRA utility curve for incomes 0.4 and 1.6, curvature slider, exact read-outs of $y_{\rm EDE}$ and $I$). No digest chart existed (the Card images of Figures 1–5 are untouched).

**直觉: 0 new.** Every setting, assumption and 定义 card already had a full digest **直觉**; all were kept.

**Gates.** `zt-check --model … --charts`: 7 charts in 42 Cards, 0 lint faults, 0 Cards without a figure, 0 without a full 直觉. `verify.mjs --model`: 0 lint faults, 0 render failures, light and dark. `qa-box.mjs --key`: 0/7 charts faulty. `check-settings.mjs`: all in the setting part, as a dependency tree (a first-use fault for $\epsilon$ caused by the first `|a|f` caption was fixed by naming the curvature in words). `term-link relink`, then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

## Claude's explanation cards (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-explain-20261226.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `1\|d` | formal | `1\|d\|d` | 9 | 7 |
| `5\|b` | empirical | `5\|b\|e` | 1 | 4 |

23 cards in all. Gate: `explain-model.mjs check` 2 models, 23 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Left as it is:** standard errors in 5 cards (`5|b|a|5|b`–`5|f`): Table I prints inequality measures with country ranks in parentheses, not standard errors. The values and ranks in the cards (India 0.410 (8=), 0.305 (3), 0.901 (11); United States 0.339 (3) and Mexico 0.492 (12) at epsilon = 1.5) match the table.
