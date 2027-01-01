# Post-Digest Model Passes Report: `chetty2014where`

- Owner: Xingtong Chen
- Generated: 2027-01-01 01:45 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=2 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=76, same_true=14, synced_terms=0 / 61 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-organize-20270101.sqlite3` (made by the main session before the batch).

**Source divisions** (`book.zh.md` headings): 题头与摘要, §I 引言, §II 代际流动的度量 (II.A 相对流动性, II.B 绝对流动性), §III 数据 (III.A 样本定义, III.B 变量定义与描述性统计), §IV 全国统计结果 (IV.A 基准估计, IV.B 基准估计的稳健性, IV.C 中间结果), §V 流动性的空间差异 (V.A 地理单元, V.B 相对与绝对流动性的度量, V.C 按通勤区划分的基准估计, V.D 空间分布模式的稳健性, V.E 中间结果), §VI 代际流动的相关因素 (VI.A 种族 … VI.G 替代性解释的比较), §VII 结论, 补充材料 (one line: the online appendix is on the QJE site), 参考文献. The `## 代际流动的地理分布` and `## 向上流动性空间差异的相关因素` headings are figure titles (Figures VI and VIII), not divisions. The digest's labels V.C.1, V.C.2 and VI.C.1–3 are not source headings, so V.C and VI.C have no subdivisions.

**Final top line** (Cards in each branch, from `check.mjs`):

| Top Card | Division | Cards |
|---|---|---|
| `/1` | 摘要 + §I 引言 (abstract chain `/1|c`, structure Card `/1|e`) | 11 |
| `/2` | §II (导言 `/2|a`, II.A `/2|b`, II.B `/2|c`, formal Model Card `/2|d`) | 23 |
| `/3` | §III (导言 `/3|a`, III.A `/3|b`, III.B `/3|c`, empirical Model Card `/3|d`) | 90 |
| `/4` | §IV (IV.A `/4|a`, IV.B `/4|j`, IV.C `/4|k`) | 16 |
| `/5` | §V (V.A `/5|a` … V.E `/5|e`, empirical Model Card `/5|f`) | 71 |
| `/6` | §VI (导言 `/6|a`, VI.A `/6|b` … VI.G `/6|h`, empirical Model Card `/6|i`) | 113 |
| `/7` | §VII 结论 (with 补充材料 note `/7|a`) | 2 |
| `/8` | 术语表 | 104 |
| `/9` | 参考文献 | 67 |

**Crossers and how they were settled.** The digest had four groups, and each held two sections. Group 1 (摘要, §I, §II): its head stayed as the §I Card with the abstract chain. The §II chain (§II note, II.A, II.B) became the §II top Card, with II.A and II.B as Side branches, and the formal measurement Model Card (15 Cards, whole) followed them, since its setting starts in §II (`sections/s03.md`). Group 2 (§III, §IV): the first §III note became the §III top Card, with III.A and III.B as Side branches. The group head became the §IV Card, and its chain split into IV.A, IV.B and IV.C. The national-estimates Model Card (73 Cards, whole) starts in §III (`sections/s04.md`, then `s05.md`), so it is filed under §III. This call could go the other way, because most of its content reports §IV. Group 3 (§V, the §VI opening note): the head became the §V Card, the chain split into V.A–V.E, and the note on Figure VIII (28 correlates) went to §VI as its opening note. Group 4 (§VI, §VII): the head became the §VI Card, with the Figure VIII caption note after the opening note, the chain split into VI.A–VI.G, and the §VII note became the §VII top Card with the note on policy and supplementary material as its Side branch. Footnote 11 (marker in §II.B) moved from §III.A to II.B (`/2|c|b`). Each of the 17 Finding Cards now stands as a Side branch of the note it confirms (the note named in its `印证` line). Their source lines named the old group Card. That Card now holds another section, so the 17 lines now read `来源：[[chetty2014where]] §x`. The note `/1|c|1` was retitled `引言开篇：…`, so that its title no longer repeats the §I lead.

**Leads.** rewrite: `/1` (§I), `/4` (§IV), `/5` (§V), `/6` (§VI). demote: `/2` (§II: the old §II note is now `/2|a`, retitled `§II 导言：以终身家庭收入的联合分布衡量代际流动`) and `/3` (§III: the old data-source note is now `/3|a`). These two demotes explain the Card count change, from 496 to 498. The root index and the structure Card `/1|e` were rewritten to the new top line, with `## 附录` (no printed appendix) and `## 参考列表`. §VII keeps its own note as head.

**Source corrections.** None made. Key numbers in the leads (0.341, 0.264–0.697, 7.5%, 67.5 and 29.8 points, 46.2 and 35.8, −0.68, 85.1, −0.580, 76%) were taken from the notes and agree with the source. The notes were not audited line by line.

**Gates.** `check.mjs chetty2014where org/chetty2014where.tree.json`: only `496 Cards before, 498 now` (the two demotes). No broken Link, and the lists are at the tail. `zt-check --tree chetty2014where`: no fault. `term-link -Step relink`, then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2027-01-01).** The `第 n 行` numbers count lines of the bilingual source (scholar file 5325, 1,605 lines), so `map.json` uses its headings. 48 place lines already had a `另见` Link. All 48 are §I lines and already named the §I Card, so 0 were retargeted and 0 were kept as finer Links. 0 place lines had no line number. `addlink.mjs` added a `另见` Link to 152 place lines without one (54 Cited Cards, two calls), each pointing to the subsection Card of its line. After the edits, relink and `-PlanOnly` gave `cards_changed` 0, `complete` true and `cards_refused` 0. `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-illustrate-20270101.sqlite3` (made by the main session before the batch). Every render ran through `renderrun.mjs`, every write through `lockrun.mjs`.

**Head.** `chetty2014where/2|d` (formal measurement framework, 15 Cards). Module: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\chetty2014where-2_d.mjs`.

**Figures (4).**
- Model Card `2|d`, three parts: (1) the order of measurement as a stepped sequence (paired incomes, proxy and no rank reversal, the two concepts, the relative statistics, the copula decomposition, the absolute statistics); (2) the graph from the joint distribution through the copula and the marginals to $\rho_{PR}$, IGE, $E[R_i\mid P_i=0.25]$ and the transition and poverty probabilities; (3) two formal axis charts computed from the model's formulas: $E[R_i\mid P_i=p]=0.5+\rho_{PR}(p-0.5)$ with a $\rho_{PR}$ slider starting at the paper's US estimate 0.341, the Danish line 0.180 dashed, the point at $p=0.25$ and its read-out; and, under bivariate lognormality, $\rho_{PR}=6\arcsin(\rho_{XY}/2)/\pi$ against $0.95\rho_{XY}$; plus panels of the two chapters.
- `2|d|a`: pair $i$ → $X_i$, $Y_i$ → the joint distribution → the transition matrix or the summary statistics.
- `2|d|a|b`: the chain "opportunity ≈ realized income" and a monotone tax-and-transfer map on schematic axes, families 甲 and 乙 in the same order before and after.
- `2|d|a|1` (chapter Card): the digest's hand-drawn HTML/svg chart of the copula decomposition was rebuilt with the kit's `graph()`, with the same message (the chart replaced the old fence in place).

**直觉.** The digest's sections on `|a`, `|a|b` and the 定义 part `|a|c` were read and kept (right and complete).

**Gates.** `zt-check --model chetty2014where/2|d --charts`: 4 charts in 15 Cards, 0 lint faults, 0 Cards without a figure, 0 without a full 直觉. `verify.mjs --model`: 0 lint faults, 0 render failures, light and dark. `qa-box.mjs --key chetty2014where`: 0/4 charts faulty. `check-settings.mjs`: `settings: all in the setting part, as a dependency tree`. `term-link -Step relink`, then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

## Claude's explanation cards (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-explain-20270101.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|d` | formal | `2\|d\|c` | 3 | 0 |
| `3\|d` | empirical | `3\|d\|d` | 1 | 6 |
| `5\|f` | empirical | `5\|f\|d` | 1 | 5 |
| `6\|i` | empirical | `6\|i\|e` | 1 | 6 |

27 cards in all. Gate: `explain-model.mjs check` 4 models, 27 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `5|f`: the main-estimate table row for `5|f|a|4|g` (Charlotte) showed the value 44.4, the San Francisco figure; it now shows 35.8 (Table III continued, row 50, column 4).
- **Left as it is:** `6|i|a|4|h`, `6|i|a|4|k`, `6|i|a|7|f`, `6|i|a|7|l` (scan2 ratio list): each card says its estimate is not significant, which matches Tables IV and VI (0.108 (0.140), -0.058 (0.090), -0.009 (0.053), 0.056 (0.073)); the numbers are the printed state-clustered standard errors.
- **Left as it is:** "5.68/2.89": the paper prints 5.68/2.89 = 0.20 where 5.68/28.9 = 0.197 is meant (English original, same misprint). The source card `5|f|a|4|m` already uses 28.9 and notes the misprint.
- **Left as it is:** "2.8%": 0.350/0.341 = 1.026 from the printed three-decimal slopes, but the unrounded slopes allow about 2.3%–2.9%, so the paper's 2.8% is not shown to be wrong; `3|d|a|6|b` keeps it. The Claude card (draft 010) now says that the difference lies within rounding.
- **Corrected:** sweep of "原书未写明类型": the four rows of the Model Card `3|d` table (Table I column 1) now say 标准误 (Table I note: standard errors in parentheses). `6|i|a|5|b`–`6|i|a|5|h` and the `6|i|a|5|c` row of the Model Card `6|i` now say state-clustered standard errors: the Table V note is silent, but the text (Section VI.B) says standard errors in this and all subsequent regressions are clustered by state, and Section VI.C says Table V is built as Table IV (whose note states state clustering). The Claude draft `025-gini99` (parent `6|i|a|5|c`) said the type and the clustering are not stated; it now gives the same reading.
- **Left as it is:** `6|i|a|5|i`, `6|i|a|5|j`, `6|i|a|5|k` (Table V columns 6–8, 13 or 12 countries): state clustering cannot apply and neither note nor text states the standard-error type, so "原书未写明类型" is true.
