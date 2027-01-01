# Post-Digest Model Passes Report: `acemoglu2005unbundling`

- Owner: Xingtong Chen
- Generated: 2027-01-01 01:45 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=62, same_true=0, synced_terms=0 / 27 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-organize-20270101.sqlite3` (made by the main session before the batch).

**Source divisions** (`book.zh.md` headings): 标题与摘要, §I 引言, §II 实证策略与数据 (II.A 产权制度与契约制度, II.B 基本设定, II.C 实证策略, II.D 定居者死亡率与 1500 年人口密度, II.E 法律渊源), §III 样本与描述性统计, §IV 单变量回归, §V 契约制度与产权制度的比较 (V.A 第一阶段结果, V.B 主要结果, V.C 半约简型结果, V.D 替代样本, V.E 额外控制变量, V.F 解释), §VI 探究黑箱内部, §VII 结论, 附录 (表 A1), 参考文献.

**Final top line** (Cards in each branch, from `check.mjs`):

| Top Card | Division | Cards |
|---|---|---|
| `/1` | 摘要 + §I 引言 (concept Model Card `/1|d`, structure Card `/1|f`) | 18 |
| `/2` | §II (II.A `/2|a`, II.B `/2|b`, empirical Model Card `/2|c`, II.C `/2|d`, II.D `/2|e`, II.E `/2|f`) | 96 |
| `/3` | §III 样本与描述性统计 | 10 |
| `/4` | §IV 单变量回归 | 15 |
| `/5` | §V (V.A `/5|a` … V.F `/5|f`) | 36 |
| `/6` | §VI 探究黑箱内部 (empirical Model Card `/6|b`) | 57 |
| `/7` | §VII 结论 | 1 |
| `/8` | 附录 表 A1 | 2 |
| `/9` | 术语表 | 68 |
| `/10` | 参考文献 | 51 |

**Crossers and how they were settled.** Digest group 1 held 摘要 + §I, II.A and II.B: its head stayed as the §I Card, the II.A and II.B chains went to §II as its first two subsections, and the cross-country 2SLS Model Card (78 Cards, whole) followed them as a Side branch of §II after II.B, where its setting starts. Group 2 held II.C–II.E and §III: its head became the §II Card, the II.C, II.D and II.E chains became subsections, and the first §III note (`核心样本聚焦前欧洲殖民地并汇集多源数据`) became the §III top Card with the rest of the §III chain as its Side branch. Group 3 held §IV, V.A and V.B: its head became the §IV Card, the V.A and V.B chains went to §V. Group 4 (V.C–V.E) became the §V Card, its chain split into V.C, V.D and V.E. Group 5 held V.F, §VI, §VII and the appendix: V.F went to §V, the head became the §VI Card with the WBES Model Card (46 Cards, whole), the §VII note and the appendix note became top Cards. Footnote Cards moved to the note that holds their marker: footnote 11 to §III (`/3|b|1|a`), footnotes 18 and 19 from V.F to the V.E notes on religion (`/5|e|1|a`) and macro policy (`/5|e|3|b`). Each of the 34 Finding Cards now stands as a Side branch of the note it confirms (the note named in its `印证` line). Their source lines named the old group Card (`来源：[[…/N]] §x`), which after the moves held another section; they now read `来源：[[acemoglu2005unbundling]] §x`.

**Leads.** rewrite: `/1` (§I), `/2` (§II), `/4` (§IV), `/5` (§V), `/6` (§VI); root index and structure Card `/1|f` rewritten to the new top line. No demote (no Card-count change). §III, §VII and the appendix keep their first note as head, with its own title.

**Source corrections.** None made. Numbers spot-checked against the source (Table 1 8.91, Table 2 4.16, Table 4 0.99 (0.29), Table 6 0.32, Table 9 0.44 (0.11), the 1.24 standard deviation) agree; the notes were not audited line by line.

**Gates.** `check.mjs acemoglu2005unbundling org/acemoglu2005unbundling.tree.json`: no fault. `zt-check --tree acemoglu2005unbundling`: no fault. `term-link -Step relink`, then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2027-01-01).** The `第 n 行` numbers count lines of the bilingual source (scholar file 5277, 999 lines), so `map.json` uses its headings, with footnote blocks that the file prints after a later heading (footnote 11, 14–16, 18–19) mapped to the note that holds the marker. Of 174 place lines in Cited Cards, 115 were retargeted (36 Cards edited), 59 already named the right Card (§I, §IV and §VI lines), 0 were kept as finer Links, 0 had no line number. `addlink.mjs plan` found 0 place lines without a `另见` Link. After the edits: relink and `-PlanOnly` `cards_changed` 0, `complete` true, `cards_refused` 0; `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate (2027-01-01)

N/A — no formal models. After Stage 1 the tree holds `1|d` concept, `2|c` empirical, `6|b` empirical; `zt-model-illustrate` runs on formal Model Cards only. `qa-box.mjs --key acemoglu2005unbundling` (through the batch render gate): 0 charts with a fault.

## Claude's explanation cards (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-explain-20270101.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `1\|d` | concept | `1\|d\|b` | 0 | 1 |
| `2\|c` | empirical | `2\|c\|f` | 1 | 5 |
| `6\|b` | empirical | `6\|b\|f` | 1 | 4 |

15 cards in all. Gate: `explain-model.mjs check` 3 models, 15 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `2|c`: the main-estimate table row for `2|c|a|5|e` (constraint on executive, investment/GDP) showed .99 with standard error .29, the numbers of the GDP row; it now shows 4.70 with standard error 1.87 (Table 4, Panel B, column 1).
- **Corrected:** `2|c`: the main-estimate table row for `2|c|a|5|g` (legal formalism, stock market capitalization) showed -.08 (.08), the credit estimate of Panel A; it now shows -.16 with standard error .07 (Table 5, Panel B, column 1).
- **Corrected:** `2|c|a|7|e`: the estimand location read "未命名表 s12-1 第 8 列"; it now reads "表 7 B 栏第 (8) 列（Without Outliers，Constraint on executive 行）" (Table 7, Panel B, column 8: .10 (.03), N = 47).
- **Left as it is:** `2|c|a|4|d`, `2|c|a|5|d`, `6|b|a|4|e` (scan2 ratio list): each card calls its estimate not significant, which matches the table (-.18 (.14) in Table 2 Panel A column 3; .05 (.24) in Table 4 Panel A column 1; -.07 (.12) in Table 9 Panel B column 1), and each number under 标准误 is the printed standard error.
