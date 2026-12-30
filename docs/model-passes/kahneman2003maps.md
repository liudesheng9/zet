# Post-Digest Model Passes Report: `kahneman2003maps`

- Owner: Xingtong Chen
- Generated: 2026-12-30 08:05 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 0 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-30)

Backup: `D:\zt\backups\zt-before-econ23-organize-20261230.sqlite3` (taken by the main session). Work folder: `D:\zt-digest\_post\econ23\kahneman2003maps\`. Every write ran under `lockrun.mjs`.

**Source divisions** (`book.zh.md`): the title section (introduction with the notes † and *, no abstract); I. 认知的架构：双系统; II. 可及性维度; III. 变化还是状态：前景理论; IV. 框架效应; V. 属性替代：判断启发式模型; VI. 原型启发式 with A. 商品定价, B. 持续片段的评估, C. 其他原型启发式; VII. 直觉思维的边界; VIII. 结语; 参考文献. No appendix.

**Final top line** (313 Cards, 307 before: six section leads created):

| Top | Card | Cards |
|---|---|---|
| 1 | 引言：以知觉类比把三条研究主线统一为直觉判断与选择的心理学 | 6 |
| 2 | I. 认知的架构：直觉的系统 1 与推理的系统 2 构成双系统 | 13 |
| 3 | II. 可及性维度：心理内容浮现的难易决定直觉判断的内容 | 9 |
| 4 | III. 变化还是状态：前景理论把收益与损失作为效用的载体 | 15 |
| 5 | IV. 框架效应：被动接受给定表述使人违背不变性 | 13 |
| 6 | V. 属性替代：判断启发式用更可及的属性替代目标属性 | 14 |
| 7 | VI. 原型启发式：以类别原型替代外延属性，导致外延忽视与单调性违背 | 15 |
| 8 | VII. 直觉思维的边界：系统 2 只在线索显著时察觉并纠正直觉错误 | 9 |
| 9 | VIII. 结语：直觉代理人受当下可及的内容引导，而非受计算能力限制 | 4 |
| 10 | 术语表 | 87 |
| 11 | 参考文献 | 127 |

**Crossers.** All three digest groups were crossers. Group 1 held the introduction, §I and §II in one note chain (1|c–1|c|16). The intro chain 1|c–1|c|2 stays under the rewritten group Card /1. The §I chain moved under the new lead /2, and the §II chain under the new lead /3. Group 2 held §III–§V in one chain (2|a–2|a|17). The old group Card kept the §III chain and became the §III lead /4. The §IV chain moved under the new lead /5, and the §V chain under the new lead /6. Group 3 held §VI–§VIII. The old group Card kept §VI and became its lead /7. The §VI preamble chain is 7|a, and the subsections are Side branches 7|b (A), 7|c (B), 7|d (C), each opened by its first note. The §VII and §VIII chains moved under the new leads /8 and /9. Findings now stand beside the notes that report them: mug market 4|a|6|a, Tom W. base rates 6|a|2|b, colonoscopy 7|c|a and 7|c|1|a, cold-pressor 7|c|2|a, Detroit murders 7|d|a|a. Model Cards, each whole, all conceptual: 2|b (dual-system architecture, starts at §I), 4|d (prospect theory, §III), 5|b (passive acceptance and framing, §IV), 6|b (attribute substitution and prototype heuristics, starts at §V). The structure Card stays at /1|e.

**Leads.** rewrite: /1, /4, /7 (old group summaries), /1|e (structure Card), root index. Created and written: /2, /3, /5, /6, /8, /9. Six Findings' source lines named an old group Card and now name the paper and the section. No source corrections: the numbers checked against the source (47/93 and 164/293, 2–2.5, 79% vs 30%, 97.4% vs 18%, 0.12 vs 0.66, 0.98 and -0.63, 85% and 89%, 80/78/88 dollars, 4.05 vs 1.82 dollars, 0.03 and 0.67) agree.

**Gates.** `check.mjs`: top line as above, `307 Cards before, 313 now`, no fault. `zt-check --tree kahneman2003maps`: `no fault`. `term-link -Step relink`: `cards_changed 0, complete true, cards_refused 0`; `-PlanOnly`: `cards_changed 0, complete true, cards_refused 0`.

**Cited Links (2026-12-30).** The `第 n 行` numbers count lines of the bilingual file named in `cited/plan.json` (scholar file 8669, 1,005 lines), not of `book.zh.md`; `map.json` uses its headings (sections, and the three §VI subsections). 312 place lines with a `另见` Link in 86 Cited Cards: 217 retargeted (66 §VII lines /7 → /8, 35 §II lines /1 → /3, 42 §IV lines /4 → /5, 35 §V lines /4 → /6, 33 §I lines /1 → /2, 4 §VI lines /7 → 7|a, 2 §VIII lines /7 → /9), 95 already on the right target (intro /1, §III /4), 0 without a line number. `addlink` added a `另见` Link to 58 place lines without one in 25 Cited Cards (22 §VI.A → 7|b, 24 §VI.B → 7|c, 12 §VI.C → 7|d). After the edits `retarget plan` shows 0 to change and `addlink plan` 0 lines. Relink `cards_changed 0`, `-PlanOnly` `cards_changed 0, complete true, cards_refused 0`; `zt-check --tree` `no fault`.

## Post-digest Stage 2: illustrate (2026-12-30)

N/A — no formal models (every Model Card of this book is a concept or empirical model).

## Claude's explanation cards (2026-12-30)

Backup: `D:\zt\backups\zt-before-econ23-explain-20261230.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|b` | concept | `2\|b\|b` | 0 | 1 |
| `4\|d` | concept | `4\|d\|b` | 0 | 1 |
| `5\|b` | concept | `5\|b\|b` | 0 | 1 |
| `6\|b` | concept | `6\|b\|b` | 0 | 1 |

8 cards in all. Gate: `explain-model.mjs check` 4 models, 8 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

## Final term-link convergence (2026-12-30)

After all three stages and the corrections, `zt-digest term-link -Step relink -CitationKey kahneman2003maps` then `-PlanOnly`: `ok  kahneman2003maps changed 8 added 67 repaired 0 refused 0 | plan 0 true` (plan: cards_changed, complete). `zt-check --tree`, settings, network, model and chart checks are the same as before the explanation pass.
