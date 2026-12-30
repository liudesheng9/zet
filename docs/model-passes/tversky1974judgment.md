# Post-Digest Model Passes Report: `tversky1974judgment`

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

Backup: `D:\zt\backups\zt-before-econ23-organize-20261230.sqlite3` (taken by the main session). Work folder: `D:\zt-digest\_post\econ23\tversky1974judgment\`. Every write ran under `lockrun.mjs`.

**Source divisions** (`book.zh.md`): the untitled introduction (heading 不确定性下的判断：启发式与偏差), 代表性启发式, 可得性启发式, 调整与锚定, 讨论, 总结, and a last heading 墨西哥的农村医疗保健？, which is a different article that the scan carries on the last page. The sections have no numbered subsections. Their run-in paragraph heads (对结果先验概率的不敏感性 and so on) are given in each lead's `小节索引`, and the digest's note chain stays one chain under each section.

**Final top line** (78 Cards, 75 before: three section leads created):

| Top | Card | Cards |
|---|---|---|
| 1 | 引言：人们依靠少数启发式判断概率，启发式有用却引起系统偏差 | 3 |
| 2 | 代表性启发式：人们按相似性判断概率，因而忽视基础比率、样本量与回归 | 17 |
| 3 | 可得性启发式：人们按实例浮现的难易判断频率与概率 | 7 |
| 4 | 调整与锚定：从起点出发的调整不充分，估计因此偏向起点 | 6 |
| 5 | 讨论：偏差并非动机所致，缺乏恰当编码使人难以纠正它 | 6 |
| 6 | 总结：三种启发式高度经济且通常有效，却导致系统性且可预测的误差 | 2 |
| 7 | 术语表 | 36 |

There is no 参考文献 top Card: the source file holds no reference list and the digest built no Cited list.

**Crossers.** Group 1 held the introduction and the three heuristic sections in one note chain (1|b, 1|b|1–17). The intro note 1|b stays under the rewritten group Card /1 (now 引言). The chains 1|b|1–8, 1|b|9–13 and 1|b|14–17 moved under three new section leads /2, /3, /4. Group 2 held 讨论 and 总结: the 总结 note (old 2|a|5, with the stray Cañedo article note as its Side branch) moved to the top line as /6. The four Finding Cards moved beside the notes that report them (2|a|1|a, 2|a|2|a, 2|a|3|a, 3|a|3|a). The conceptual Model Card (old 1|g, now 2|b, level 5) starts at §代表性启发式 (s01:13) and is filed there whole. The structure Card stays at /1|h.

**Leads.** rewrite: /1 (old group summary), /5 (old group summary, retitled 讨论), /6 (old 总结 note, retitled, position line added), /1|h (structure Card), root index. created and written: /2, /3, /4 (no old head existed for these sections). The four Findings' source lines named the old group Card `[[…/1]]` and now name the paper. No source corrections: the numbers checked against `book.zh.md` (5.44, 21/21/53, 8:1 and 16:1, 70/20/45, 25/45, 512/2,250/40,320, 0.50/0.48/0.52, 24% and 26%, 3:1) all agree.

**Gates.** `check.mjs`: top line as above, `75 Cards before, 78 now`, no fault. `zt-check --tree tversky1974judgment`: `no fault`. `term-link -Step relink`: `cards_changed 1, complete true, cards_refused 0`; `-PlanOnly` afterwards: `cards_changed 0, complete true, cards_refused 0`.

**Cited Links (2026-12-30).** The tree has no Cited Cards, and no Cited or Term Card has a `（第 n 行）` place line or a `另见 [[tversky1974judgment/N]]` Link: 0 lines retargeted, 0 kept, 0 added, 0 without a line number.

## Post-digest Stage 2: illustrate (2026-12-30)

N/A — no formal models (every Model Card of this book is a concept or empirical model).

## Claude's explanation cards (2026-12-30)

Backup: `D:\zt\backups\zt-before-econ23-explain-20261230.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|b` | concept | `2\|b\|b` | 0 | 1 |

2 cards in all. Gate: `explain-model.mjs check` 1 models, 2 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

## Final term-link convergence (2026-12-30)

After all three stages and the corrections, `zt-digest term-link -Step relink -CitationKey tversky1974judgment` then `-PlanOnly`: `ok  tversky1974judgment changed 2 added 8 repaired 0 refused 0 | plan 0 true` (plan: cards_changed, complete). `zt-check --tree`, settings, network, model and chart checks are the same as before the explanation pass.
