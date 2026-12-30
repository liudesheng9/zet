# Post-Digest Model Passes Report: `angrist1995identification`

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

Backup: `D:\zt\backups\zt-before-econ23-organize-20261230.sqlite3` (taken by the main session). Scratch: `D:\zt-digest\_post\econ23\angrist1995identification\`.

**Source divisions** (`book.zh.md`): 封面与摘要; 1. 引言; 2. 模型; 3. 识别 (the heading `例 2 考虑以下模型` is a misparsed example inside §3, not a section); 4. 估计; 5. 示例; 6. 结论; 附录 (定理 1 的证明, 定理 2 的证明); 参考文献. Sections 1–6 have no subsections.

**Final top line** (Cards per branch):

| Top | Division | Cards |
| --- | --- | --- |
| 1 | 1. 引言 (with 封面与摘要; structure Card `1|e`) | 5 |
| 2 | 2. 模型 (formal Model Card `2|b`, 26 Cards) | 28 |
| 3 | 3. 识别 | 7 |
| 4 | 4. 估计 | 12 |
| 5 | 5. 示例 | 7 |
| 6 | 6. 结论 | 2 |
| 7 | 附录 (定理 1 与定理 2 的证明) | 7 |
| 8 | 术语表 | 46 |
| 9 | 参考文献 | 21 |

132 Cards before, 136 after: four new section Cards (§2, §3, §5, §6). No demotes.

**Crossers and how they were settled.**
- Group 1 (old `1`) held 摘要, §1, §2 and §3 in one Direct chain: `1|c..1|c|2` (摘要, §1) stay under the old lead, rewritten as §1. Old `1|c|3` (§2) went under a new §2 Card, and the formal Model Card old `1|d` (its setting is the §2 potential-response framework) followed it → `2|b`. The §3 chain `1|c|4..1|c|7` (with 例 1 and 例 2 as Side branches) went under a new §3 Card.
- Group 2 (old `2`, now `4`) held §4, §5, §6 and the proof of Theorem 1: `2|a..2|a|6` stay under the old lead, rewritten as §4. Old `2|a|7` (with 例 4–7) went under a new §5 Card, old `2|a|8` under a new §6 Card, old `2|a|9` (定理 1 的证明) to the 附录 Card as its first Side branch.
- Group 3 (old `3`, now `7`, 定理 2 的证明) became the 附录 Card, with the proofs of Theorem 1 (`7|a`) and Theorem 2 (`7|b..7|b|4`) as its two Side branches.
- The tree had no Finding or Event Cards and no figure Cards.

**Leads written** (all `rewrite`): `1` §1, `2` §2, `3` §3, `4` §4, `5` §5, `6` §6, `7` 附录 (with 小节索引); the root index and the structure Card `1|e` rewritten to the new top line.

**Source corrections**: none needed. The digest notes already flag two inconsistencies of the printed source (例 1 participation rates in `3|a|a`, 例 3 ratio for $Z_1$ in `4|a|5|a`) and two typos (weight denominator in `4|a|3`, "分子" and the missing $dz$ in (5) in `7|b`); they were left as written.

**Gates**: `check.mjs`: top line only, `132 Cards before, 136 now` (the four new section Cards); `zt-check --tree angrist1995identification`: no fault; `term-link -Step relink`: cards_changed 0, complete true, cards_refused 0; `-PlanOnly`: cards_changed 0, complete true, cards_refused 0.

**Cited Links (2026-12-30).** The 另见 Links of the Cited list now point at the Card that holds the cited passage (map: `D:/zt-digest/_post/econ23/cited/angrist1995identification/map.json`; the line numbers are those of the bilingual source file that the Cited plan read, scholar file 9851). 47 place lines in 17 Cited Cards retargeted, 0 kept, 0 without a line number; Term Cards carry no such Links. `addlink.mjs plan`: 0 place lines without a 另见 Link. Gates: term-link relink then -PlanOnly cards_changed 0, complete true, cards_refused 0; zt-check --tree no fault.

## Post-digest Stage 2: illustrate (2026-12-30)

**Backup**: `D:\zt\backups\zt-before-econ23-illustrate-20261230.sqlite3`.

**Head**: `angrist1995identification/2|b` (formal, econometric: no game). **Module**: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\angrist1995identification-2_b.mjs`.

**Figures (5)**:
- `2|b` Model Card, three parts: (1) the order of identification and estimation (potential responses, condition 1, condition 2, the criterion, Theorem 1, form (3), Theorem 2) as a stepped sequence; (2) the causal and selection structure (latent type, potential participation set, $D=D_Z$, $Y=Y_D$) and the table of the four participation types (the reverse changers excluded by condition 2); (3) a formal axis chart of Theorem 2's weight $\lambda(z)$ with a slider for the instrument's mean, a second axis chart of the 2SLS limit $\alpha_\lambda$ against that mean with $\alpha_0=1$, both computed from example 2's latent-index model with stated drawing values ($\gamma=1$, $\nu\sim N(0,1)$, $Z\sim N(m,1)$, $E[\eta\mid\nu]=1+\nu/2$), and the four group means of example 1 from the paper.
- `2|b|a`: $Y=DY_1+(1-D)Y_0$ and the observed/missing table of potential responses.
- `2|b|a|b`: condition 1 as a graph (joint independence, $Z$ selects $D_Z$) and a 示意 bar chart of a non-constant $P_z$.
- `2|b|a|c`: table of the four $(D_z,D_w)$ pairs, which condition 2 allows and which it forbids.
- `2|b|a|e`: 示意 axis chart of the grouped equation (2) (points $(P_{z_k},Y_k)$, slope $\alpha_\lambda$) and the probability transform $\tilde Z=P_Z$.

**直觉**: 0 written. The digest's 直觉 sections on `|a`, `|b`, `|c`, `|e` and the chapter cards are right and complete and were kept. No 定义 part in the model.

**Gates**: `zt-check --model "angrist1995identification/2|b" --charts`: 5 charts in 26 cards, 0 lint faults, 0 cards without a figure, 0 without a full 直觉. `verify.mjs --model`: 0 lint faults, 0 render failures, light and dark. `qa-box.mjs --key angrist1995identification`: 0/5 charts faulty. `check-settings.mjs`: all in the setting part, as a dependency tree (advice only: `H|a|b` states 11 things, which predates this pass). `term-link -Step relink`, then `-PlanOnly`: cards_changed 0, complete true, cards_refused 0.

## Claude's explanation cards (2026-12-30)

Backup: `D:\zt\backups\zt-before-econ23-explain-20261230.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|b` | formal | `2\|b\|c` | 7 | 0 |

8 cards in all. Gate: `explain-model.mjs check` 1 models, 8 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `2|b|a|b`: 条件 1 无显示式；其两项要求在 002（朴素比较为何需要工具）、003（单调性）与 006（定理 1 证明第一步）中读过。

## Final term-link convergence (2026-12-30)

After all three stages and the corrections, `zt-digest term-link -Step relink -CitationKey angrist1995identification` then `-PlanOnly`: `ok  angrist1995identification changed 8 added 21 repaired 0 refused 0 | plan 0 true` (plan: cards_changed, complete). `zt-check --tree`, settings, network, model and chart checks are the same as before the explanation pass.
