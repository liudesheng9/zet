# Post-Digest Model Passes Report: `wager2018estimation`

- Owner: Xingtong Chen
- Generated: 2027-01-01 01:45 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `zero_move_hygiene` | reasons=['zero_move_hygiene'] |
| Step 7b Stage 4 Import | `ok` | rounds=1 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 7 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-organize-20270101.sqlite3`. Scratch: `D:\zt-digest\_post\econ25\wager2018estimation\`.

**Source divisions** (`book.zh.md`): 摘要, 文章历史, 关键词; §1 引言 (1.1 相关研究); §2 因果森林 (2.1–2.4, with the boxes 程序 1 and 程序 2 printed inside §2.4); §3 随机森林的渐近理论 (preamble, 3.1, 3.2, 3.3 with 3.3.1 and 3.3.2); §4 异质性处理效应的推断; §5 模拟实验 (preamble, 5.1, 5.2); §6 讨论. The source file holds no appendix (the supplementary Appendices A and B are only named in §5.2 and Remark 2).

**Final top line** (Cards per branch): 1 §1 引言（含摘要）(16) · 2 §2 因果森林 (51, with the formal model `2|b`) · 3 §3 随机森林的渐近理论 (74, with the formal model `3|b`) · 4 §4 异质性处理效应的推断 (6) · 5 §5 模拟实验 (68, with the simulation model `5|b`) · 6 §6 讨论 (2) · 7 术语表 (76) · 8 参考文献 (77). 370 Cards before, 371 after: one new summary Card (§3.3, demote).

**Crossers.** All six digest groups were crossers, and by chance the count of groups equals the count of sections, so each top Card now leads the section of its number. Group 1 (§1, §1.1, §2.1, the causal-forest model): §1.1 chain became `1|b`; §2.1 chain and the model moved to §2 (`2|a`, `2|b`). Group 2 (§2.2–§2.4, 程序 1): its chain split by subsection (`2|c`, `2|d`, `2|e`). Group 3 (程序 2 with Remarks 1–2, §3, §3.1, regression-forest model): 程序 2 joined the §2.4 chain after the 倾向树 note (`2|e|5`); §3 stays under 3 with §3.1 as `3|c`. Group 4 (§3.2, §3.3, §3.3.1): moved under 3 (`3|d`, `3|e`). Group 5 (§3.3.2, §4, §5, §5.1, simulation model): §3.3.2 went under §3.3 (`3|e|c`), §4 under 4 (`4|b`), §5 and §5.1 stay under 5. Group 6 (§5.2, §6, six Findings): §5.2 chain moved to 5 (`5|d`), §6 stays under 6 (`6|h`). Each Finding stands beside the note that reports its table or figure (Table 1 `5|d`, Figure 1 `5|d|1`, Table 2 `5|d|2`, Table 3 `5|d|3`, Figure 2 `5|d|3|b`).

**Models after the move** (not edited): `2|b` formal (29 Cards, was `1|d`), `3|b` formal (43 Cards, was `3|b`), `5|b` simulation/empirical (49 Cards, was `5|b`).

**Leads.** demote: `3|e` (§3.3; the old head, the Hájek-projection note, is now the §3.3 preamble `3|e|a`). rewrite: root index (through `edit_card`, since a Literature Card takes its title from BibTeX), structure Card `1|c`, heads `1`–`6` with 小节索引 in §1, §2, §3 and §5. Six Finding source lines `来源：[[wager2018estimation/6]] §5.2` now read `来源：[[wager2018estimation]] §5.2`, because `6` now leads §6. No Card contradicted the source (Tables 1–3 and Figure 1 numbers checked).

**Gates.** `check.mjs`: top line as above, "370 Cards before, 371 now", no fault. `zt-check --tree wager2018estimation`: no fault. `term-link -Step relink` then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2027-01-01).** Line numbers match the bilingual source of `cited/plan.json` (1,185 lines), not `book.zh.md`. Map at subsection level, with footnotes 1–7, 9 and 10 and Remarks 1–4 mapped to the Cards that hold them. Retargeted 254 `另见` Links in 73 Cards, kept 0, already right 0; one place line without a line number (`8|k`, kept). Six place lines without a `另见` Link (§6, lines 1009/1011, in `8|e`, `8|u`, `8|bm`) got one to `6|h`. Relink: `cards_changed` 0, `complete` true, `cards_refused` 0; `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-illustrate-20270101.sqlite3`. Skill: `zt-model-illustrate` (chart kit, SVG only). Every render went through `renderrun.mjs`, every write through `lockrun.mjs`.

**Heads and modules.** `wager2018estimation/2|b` (formal, 29 Cards): `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\wager2018estimation-2_b.mjs`. `wager2018estimation/3|b` (formal, 43 Cards): `modules\wager2018estimation-3_b.mjs`. Both are econometric models, so the Model Card figure takes the three parts in the form of an estimator: the order of the argument, the causal and selection structure, and a formal axis chart computed from the model's own formulas.

**Figures (8).** `2|b`: Model Card (order from potential outcomes to Theorem 4.1; causal and selection structure with unconfoundedness and honesty; plot of the conditional variance σ²/(e(1−e)) of the IPW term of identity (3) against the propensity, with an overlap-band slider ε, two potential-outcome moments stated as drawing assumptions), `|a` (table of observed and missing potential outcomes, the τ(x) identity), `|a|b` (unconfoundedness: the excluded channel), `|a|c` (overlap band and two Lipschitz conditional means, 示意), `|a|d` (the four Theorem 3.1 conditions imposed on both potential outcomes). `3|b`: Model Card (order of the argument; which condition feeds which intermediate property; plot of the bias exponent βb from Theorem 3.2 against the sd exponent (1−β)/2, with sliders α and d/π, crossing exactly at β_min of (14)), `|a` (from the sample to the subsampled forest (11)), `|a|g` (what the data and moment assumptions restrict).

**直觉.** 0 new: the digest's 直觉 sections on every 设定/假设/定义 Card were read, found right and complete, and kept.

**Gates.** `zt-check --model … --charts`: `2|b` 5 charts in 29 Cards, `3|b` 3 charts in 43 Cards; 0 lint faults, 0 Cards without a figure, 0 without a full 直觉. `zt-check --model … --skip-shared`: faults 0 on both. `verify.mjs --model`: 0 lint faults, 0 render failures, light and dark, on both. `qa-box.mjs --key wager2018estimation`: 0/8 charts faulty. `check-settings.mjs`: "settings: all in the setting part, as a dependency tree" on both. `term-link -Step relink` then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

## Claude's explanation cards (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-explain-20270101.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|b` | formal | `2\|b\|c` | 12 | 0 |
| `3\|b` | formal | `3\|b\|c` | 15 | 1 |
| `5\|b` | empirical | `5\|b\|e` | 1 | 4 |

36 cards in all. Gate: `explain-model.mjs check` 3 models, 36 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `3|b|a|h`: 式（13）与式（8）相同，只把因果树估计 τ̂ 换成回归树预测 μ̂；已在 2|b|a|g 下的 解读 (8) 卡中逐项解释（草稿 007）。

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `5|b|a|6|a`: in Table 3 the card gave the 100-NN coverage as 0.67 (1) for d=5 and 0.58 (1) for d=6. The table prints 0.67 (0) and 0.58 (0), and the card now agrees. Source: Section 5.2, Table 3.
- **Corrected:** `2|b|a|3|b`: the card said Theorem 4.1 ends with only '(7) holds' and does not state that the variance estimate is consistent. It now says the theorem itself states that the infinitesimal jackknife estimates the causal forest's variance consistently. The explanatory sentence from the Section 2 text stays, and the paragraph about a 'difference' is removed. Source: Section 4, Theorem 4.1.
- **Corrected:** `2|b|a|h`: the card added 'each group keeps at least k observations per leaf' to the double-sample case of Definition 2b. That condition belongs to Definition 4b (regularity) and Procedure 1, so it is removed. Source: Section 4, Definition 2b.
- **Left as it is:** `3|b|a|3|a` (stale list, '第 11 章'): the text cites Van der Vaart (2000), Chapter 11, a chapter of a book, not of the model.
- **Corrected:** sweep of "原书未写明类型": the 5 rows of the Model Card `5|b` table (Tables 1–3) said the type of the bracketed number is not stated. The table captions state it is the rounded standard sampling error of the last printed digit over 500, 25 and 40 simulation replications; the rows now say so (for example (1) = about 0.01). The estimate cards already said so.
