# Post-Digest Model Passes Report: `card1994minimum`

- Owner: Xingtong Chen
- Generated: 2026-12-26 08:29 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=2, same_true=0, synced_terms=0 / 16 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-organize-20261226.sqlite3`. Scratch: `D:\zt-digest\_post\econ40\card1994minimum\`.

**Source divisions** (`book.zh.md`): 摘要与引言 (unnumbered), 一 新泽西州的法律, 二 样本设计与评估, 三 最低工资上调的就业效应 (A 双重差分, B 回归调整模型, C 设定检验, D 全职与兼职替代, E 其他与就业相关的度量指标), 四 非工资抵消, 五 价格效应, 六 新开门店, 七 更广泛证据, 八 解释 (A 标准竞争模型, B 替代模型), 九 结论. No appendix.

**Final top line** (Cards per branch): 1 引言 (6) · 2 一 (5) · 3 二 (10) · 4 三 (97) · 5 四 (10) · 6 五 (13) · 7 六 (32) · 8 七 (19) · 9 八 (29) · 10 九 (3) · 11 术语表 (45) · 12 参考文献 (21). 285 Cards before, 291 after: six new section heads (引言, 一, 四, 六, 七, 九).

**Crossers.** All four digest groups crossed sections. Group 1 (引言–§III.A): its head became §II (the most notes); 引言 and §I notes to new heads; §III.A note and the DiD Model Card to §III; the four §II Findings beside the Table 1 note. Group 2 (§III.B–D): head became §III; B, C, D split into Side branches of §III, seven §III.B Findings beside their notes. Group 3 (§III.E–§VII): head became §V (the most notes); §III.E with its Finding to §III, footnote 24 beside the Table 6 note of §III.D, §IV to a new head (five Findings beside the meal and wage-profile notes), §VI and §VII notes with their Model Cards to new heads; four §V Findings beside the price notes. Group 4 (§VIII–§IX): head stays §VIII with preamble, A and B as Side branches; the competitive Model Card beside the §VIII.A note, the monopsony and search Model Cards beside their notes; four Findings beside the price and recruitment-bonus notes; §IX notes to a new head.

**Models after the move:** `4|f` empirical (DiD and reduced form), `4|g` concept (full/part-time substitution), `7|b` empirical (McDonald's openings), `8|b` empirical (CPS employment rates), `9|b|a` concept (competitive model), `9|c|b` concept (monopsony), `9|c|1|a` concept (equilibrium search). No model Card edited.

**Leads** (all `rewrite`): root index, structure Card `1|b`, heads `1`–`10`. Corrections a move made false: 25 Finding `来源` lines linked old group Cards, now the tree root; footnote 24 Card `4|d|1|b` linked "§3.D" to the old group 2 (now §III), now `4|d`. No source contradictions found (the §III lead uses the text's 2.76 FTE, t = 2.03; Table 3 prints 2.75, s.e. 1.34).

**Gates.** `check.mjs`: top line as above, "285 Cards before, 291 now", no fault. `zt-check --tree`: no fault. `term-link relink` then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2026-12-26).** Line numbers match the bilingual source of `cited/plan.json`. Retargeted 55 `另见` Links in 20 Cards, kept 0, without a line number 0. No place line lacked a `另见` Link (addlink plan: 0 lines). Relink: `cards_changed` 0, `complete` true, `cards_refused` 0; `zt-check --tree`: no fault.
