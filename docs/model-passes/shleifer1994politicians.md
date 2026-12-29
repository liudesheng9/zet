# Post-Digest Model Passes Report: `shleifer1994politicians`

- Owner: Xingtong Chen
- Generated: 2026-12-28 21:55 UTC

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

## Post-digest Stage 1: literature organize (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-organize-20261228.sqlite3`. Scratch: `D:\zt-digest\_post\helium40\shleifer1994politicians\`.

**Source divisions** (`book.zh.md`): 摘要 (unnumbered), 一、引言, 二、模型, 三、分析 (威胁点与联合效率, 存在贿赂时的均衡, 无贿赂时的均衡：政治家控制, 无贿赂时的均衡：经理控制, 比较静态分析, 小结), 四、补贴受限的模型, 五、私有化与国有化, 六、结论. No appendix.

**Final top line** (Cards per branch): 1 §一 引言 (7) · 2 §二 模型 (45, with the Model Card) · 3 §三 分析 (15) · 4 §四 (4) · 5 §五 (4) · 6 §六 (2) · 7 术语表 (57) · 8 参考文献 (40). 171 Cards before, 175 after: four new heads (§一, §二, §四, §六).

**Crossers.** Both digest groups crossed divisions. Group 1 (§一–§三, one Direct chain of 25 notes): its head became the §三 lead, since §三 held most of its notes. The §一 notes and the structure Card went to a new §一 head, the §二 notes and the Model Card to a new §二 head. The §三 chain was cut into its six subsections, each a Side branch of the §三 lead in source order. Group 2 (§四–§六): its head became the §五 lead (tie §四/§五, the later division wins). The §四 and §六 notes went to new heads. The tree has no Finding or Event Cards.

**Models after the move:** `2|b` formal (政企纳什谈判、体面约束与产权配置, covers §二–§五), filed under §二 where it starts. No model Card edited.

**Leads** (all `rewrite`): root index, structure Card `1|b`, heads `1`–`6` (`3` and `5` were digest group summaries; `1`, `2`, `4`, `6` new). No source contradictions found.

**Gates.** `check.mjs`: top line as above, "171 Cards before, 175 now", no fault. `zt-check --tree`: no fault (after one "changing read view" retry). `term-link relink` then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2026-12-28).** Line numbers match the bilingual source of `cited/plan.json` (file 5447), not `book.zh.md`. Map: section Cards for §一, §二, §四–§六, the six subsection heads for §三. Retargeted 69 `另见` Links in 29 Cards, kept 0, already right 6–8, without a line number 0. Added a `另见` Link to 16 place lines without one, in 8 Cards (all §三 subsections). Relink: `cards_changed` 0, `complete` true, `cards_refused` 0; `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-illustrate-20261228.sqlite3`. Head: `shleifer1994politicians/2|b` (formal). Module: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\shleifer1994politicians-2_b.mjs`.

**Figures (5).** Model Card: three parts (一 谈判与求解顺序: six stages and the players' problems; 二 因果结构: control right, $\alpha,\pi$, $B,C$, bribe channel and $K$ through the threat point and the Nash bargain to $(L,T)$, $b$ and welfare; 三 比较静态: the $(L,T)$ plane of Figure I with an $\alpha$ slider, computed from 示意 forms $B=2\sqrt L$, $C=0.4T^2$, $w=\pi=1$, showing the curve $B'(L)=wC'(T)$, the joint efficient point, the political threat point on $T=wL-\alpha\pi$ and the manager no-bribe point; the equilibrium bribes (13)–(14) against $\alpha$; eight panels of propositions 1–15). Setting cards: `|a` (flows of $t$, $T$, $b$ and the utilities as chains), `|a|b` (B concave, C convex under the 45° line, two plots, 示意), `|a|c` (2×2 table of the four firm structures), `|a|f` (two-piece decency-constraint bound of Figure II with an $\alpha$ slider, 示意 with $K=0.2$). Axes carry only 0, 1 and named ticks ($L^*$, $L_d$, $L_m$, $T^*$, $T_d$, $T_m$, $(\alpha\pi-K)/(\alpha w)$).

**直觉.** 0 written: the digest's 直觉 on `|a`, `|a|b`, `|a|c`, `|a|f` were right and complete and stay unchanged.

**Gates.** `zt-check --model … --charts`: 5 charts in 38 cards, 0 lint faults, 0 without a figure, 0 without a full 直觉. `verify.mjs --model`: 0 lint faults, 0 render failures (light and dark, every part looked at). `qa-box.mjs --key`: 0/5 charts faulty. `term-link relink` then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0. `check-settings.mjs`: all in the setting part (the `balance` advice on `|a` predates this pass).

## Claude's explanation cards (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-explain-20261228.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|b` | formal | `2\|b\|c` | 5 | 9 |

15 cards in all. Gate: `explain-model.mjs check` 1 models, 15 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.
