# Post-Digest Model Passes Report: `cho1987signaling`

- Owner: Xingtong Chen
- Generated: 2027-01-01 01:45 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=False |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 0 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-organize-20270101.sqlite3` (made by the main session before the batch).

**Source divisions** (`book.zh.md` headings): 摘要, §I 引言, §II 一个简单例子, §III 形式化设定与预备知识 (III.1 信号博弈, III.2 三个事实, III.3 稳定性回顾), §IV 选择指南 (IV.1 一般纲领, IV.2 占优, IV.3 均衡占优与直觉准则, IV.4 神性准则, IV.5 绝非弱最优反应), §V Spence 信号模型 (unlabelled preamble, 情形 A, 情形 B), §VI 结语, 参考文献. No appendix.

**Final top line** (Cards in each branch, from `check.mjs`):

| Top Card | Division | Cards |
|---|---|---|
| `/1` | 摘要 + §I 引言 (with the structure Card `/1|e`) | 7 |
| `/2` | §II 一个简单例子 | 4 |
| `/3` | §III (III.1 `/3|a`, Model Card `/3|b`, III.2 `/3|c`, III.3 `/3|d`) | 49 |
| `/4` | §IV (IV.1 `/4|a` … IV.5 `/4|e`) | 19 |
| `/5` | §V (preamble `/5|a`, Model Card `/5|b`, 情形 A `/5|c`, 情形 B `/5|d`) | 30 |
| `/6` | §VI 结语 | 7 |
| `/7` | 术语表 | 78 |
| `/8` | 参考文献 | 29 |

**Crossers and how they were settled.** Digest group 1 held 摘要 + §I, §II and §III.1: its head stayed as the §I Card, §II's first note (`II. 啤酒与咸派例子：博弈结构与信息集设定`) became the §II top Card with the other three §II notes as its Side chain, and the §III.1 chain went to §III. Group 2 held §III.2, §III.3 and §IV.1: its head became the §III Card, the IV.1 chain went to §IV. Group 3 (IV.2–IV.4) became the §IV Card, its single chain split into IV.2, IV.3 and IV.4 subsections. Group 4 held §IV.5, §V and 情形 A: the IV.5 chain went to §IV, the head became the §V Card, the chain split into the preamble and 情形 A. Group 5 held 情形 B and §VI: 情形 B went to §V, the head became the §VI Card. The formal Model Card `一般双人信号博弈与稳定性精炼准则框架` (36 Cards, whole) now stands at `/3|b` after the §III.1 subsection, where its setting starts; the Spence Model Card (21 Cards, whole) at `/5|b` after the §V preamble.

**Leads.** rewrite: `/1` (§I), `/3` (§III), `/4` (§IV), `/5` (§V), `/6` (§VI); root index and structure Card `/1|e` rewritten to the new top line. No demote (no Card-count change). §II keeps its head Card with its own title.

**Source corrections.** None made. The notes were read for placement against the source headings; no plain contradiction of the source met the eye, but they were not audited line by line.

**Gates.** `check.mjs cho1987signaling org/cho1987signaling.tree.json`: no fault. `zt-check --tree cho1987signaling`: no fault. `term-link -Step relink`, then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2027-01-01).** The `第 n 行` numbers count lines of the bilingual source (scholar file 8547, 1,229 lines), so `map.json` uses its headings. Of 106 place lines in Cited Cards, 54 were retargeted to the subsection Card that now holds the passage (21 Cards edited), 52 already named the right Card (§I and §VI lines), 0 were kept as finer Links, 0 had no line number. `addlink.mjs plan` found 0 place lines without a `另见` Link. After the edits: relink and `-PlanOnly` `cards_changed` 0, `complete` true, `cards_refused` 0; `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-illustrate-20270101.sqlite3` (made by the main session before the batch).

**Heads.** `cho1987signaling/3|b` (一般双人信号博弈与稳定性精炼准则框架, 36 Cards) and `cho1987signaling/5|b` (Spence 信号模型, 21 Cards). Both are still formal Model Cards. Neither had a digest ```chart fence, so no digest axis chart needed a rebuild.

**Modules.** `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\cho1987signaling-3_b.mjs` and `cho1987signaling-5_b.mjs`.

**Figures (7) and 直觉 (1).**
- `3|b`: 3 figures. The Model Card has three parts. Part 1 is the order of moves with the beer-quiche game tree of figure I (payoffs, the beer information set, the beer equilibrium path). Part 2 is the causal graph from type, strategy and belief to the response and u*(t), with the two-step test as a chain. Part 3 is a formal axis chart of the intuitive criterion on the quiche equilibrium, computed from the paper's numbers, followed by the ladder of criteria for chapters 2–5. `|a` shows the signaling game as a T+1-player game. `|a|c` shows the genericity argument and facts 1–3. All existing 直觉 sections were correct and were kept.
- `5|b`: 4 figures. The Model Card has three parts. Part 1 is the 4-stage order of moves. Part 2 is the causal graph with the wage feedback. Part 3 has two formal axis charts with sliders (the Riley construction with k2, and pooling against the prior π2), followed by panels for chapters 1–3. The parameters are drawn for the figure and the caption says so. `|a` shows the game graph and the utility chain. `|a|b` is a 示意 chart of three ordered indifference curves. `|a|d` compares the base order of moves with the variant order. One 直觉 was rewritten (`|a`), and the others were kept.

**Gates.**

| Gate | `3|b` | `5|b` |
|---|---|---|
| `zt-check --model --charts` | 3 charts in 36 Cards: 0 lint faults, 0 Cards without a figure, 0 without a full 直觉 | 4 charts in 21 Cards: 0 lint faults, 0 Cards without a figure, 0 without a full 直觉 |
| `verify.mjs --model` (light and dark) | 0 lint faults, 0 render failures, 0 without a figure, 0 without a full 直觉 | 0 lint faults, 0 render failures, 0 without a figure, 0 without a full 直觉 |
| `check-settings.mjs` | advice only (pre-existing uses of the word 假设), settings in one dependency tree | settings in one dependency tree |

`qa-box.mjs --key cho1987signaling` found 0 faulty charts in 7. `term-link -Step relink`, then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

## Claude's explanation cards (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-explain-20270101.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `3\|b` | formal | `3\|b\|c` | 5 | 7 |
| `5\|b` | formal | `5\|b\|c` | 3 | 4 |

21 cards in all. Gate: `explain-model.mjs check` 2 models, 21 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.
