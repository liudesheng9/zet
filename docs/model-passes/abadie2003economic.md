# Post-Digest Model Passes Report: `abadie2003economic`

- Owner: Xingtong Chen
- Generated: 2026-12-26 08:29 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=2 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=4, same_true=0, synced_terms=0 / 19 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-organize-20261226.sqlite3`. Scratch: `D:\zt-digest\_post\econ40\abadie2003economic\`.

**Source divisions** (`book.zh.md`): 摘要与引言 (unnumbered), I ETA 恐怖活动简史, II 合成巴斯克地区 (A 分析方法与主要结果, B 安慰剂研究, C 讨论), III 停火作为自然实验 (A 分析方法与主要结果, B 讨论, C 替代模型), IV 总结与结论, 附录 A 数据来源, 附录 B 技术细节.

**Final top line** (Cards per branch): 1 引言 (7) · 2 I (9) · 3 II (87) · 4 III (74) · 5 IV (3) · 6 附录 A (2) · 7 附录 B (38) · 8 术语表 (55) · 9 参考文献 (38). 310 Cards before, 314 after: four new heads (引言, I, IV, 附录 A).

**Crossers.** All three digest groups crossed divisions. Group 1 (引言–§II.A): head became §II; 引言 notes and the structure Card to a new head; §I notes with their events and Findings to a new head. Group 2 (§II.B–§III.A): head became §III; §II.B and §II.C chains with their Findings to §II; §III.A chain, its Findings and the event-study Model Card stay. Group 3 (§III.B–附录 B): head became 附录 B, since §III already had group 2’s head; §III.B and §III.C chains with their Findings to §III; §IV and 附录 A notes to new heads. Findings sit beside the note that reports them.

**Models after the move:** `3|d` empirical (synthetic control), `3|e` empirical (impulse response), `4|d` empirical (truce event study), `7|b` formal (synthetic-control weights), `7|c` formal (buy-and-hold portfolio). No model Card edited.

**Leads** (all `rewrite`): root index, structure Card `1|b`, heads `1`–`7`. Corrections a move made false: 30 Finding `来源` lines linked old group Cards, now the tree root (edits rebuilt on live bodies after one call met a stale cross-book Link to `barberis2003survey`, which a sibling's moves had renamed). No source contradictions found.

**Gates.** `check.mjs`: top line as above, "310 Cards before, 314 now", no fault. `zt-check --tree`: no fault. `term-link relink` then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2026-12-26).** Line numbers match the bilingual source of `cited/plan.json`. Retargeted 96 `另见` Links in 37 Cards, kept 0, without a line number 0. No place line lacked a `另见` Link (addlink plan: 0 lines). Relink: `cards_changed` 0, `complete` true, `cards_refused` 0; `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate (2026-12-26)

- Backup: `D:\zt\backups\zt-before-econ40-illustrate-20261226.sqlite3`.
- Heads: `abadie2003economic/7|b` (synthetic-control bilevel optimization), `abadie2003economic/7|c` (buy-and-hold portfolio accounting). Both formal Model Cards.
- Modules: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\abadie2003economic-7_b.mjs`, `...\abadie2003economic-7_c.mjs`.
- Figures: 9 (7|b: Model Card in three parts, setting `|a`, assumptions `|a|b`, `|a|c`; 7|c: Model Card in three parts, settings `|a`, `|a|d`, assumption `|a|b`, definition `|a|c`). Formal axis charts: Table 3 bars (per-capita GDP; investment, industry, marketable services, illiterates), the J=3 weight simplex, the weight-recursion plot with an R_t slider, and the two-stock weight drift over the 747 daily returns (computed from the recursion; return values stated as examples).
- 直觉: the existing digest sections were kept (all right and complete); no new section written.
- Gates: `zt-check --model <head> --charts` 0 lint faults, 0 Cards without a figure, 0 without a full 直觉 (both heads); `verify.mjs --model` 0 lint faults, 0 render failures (both heads); `qa-box.mjs --key abadie2003economic` 0/9 charts faulty; term-link relink and `-PlanOnly`: complete true, cards_changed 0, cards_refused 0; `check-settings.mjs`: all in the setting part (advice lines only, pre-existing). A rerun of each module prints `same` for every Card.

## Claude's explanation cards (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-explain-20261226.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `3\|d` | empirical | `3\|d\|c` | 1 | 4 |
| `3\|e` | empirical | `3\|e\|c` | 1 | 3 |
| `4\|d` | empirical | `4\|d\|c` | 1 | 3 |
| `7\|b` | formal | `7\|b\|c` | 5 | 1 |
| `7\|c` | formal | `7\|c\|c` | 6 | 0 |

30 cards in all. Gate: `explain-model.mjs check` 5 models, 30 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Left as it is:** standard errors (notgiven list) in `3|d|a|3|b`, `3|d|a|3|c`, `3|d|a|4|b`, `3|d|a|4|d`, `3|e|a|3|e`: Tables 2 and 3 are descriptive and the R² of Table B1 has no standard error.
- **Left as it is:** scan2 entries `4|d|a|3|g` (0.0005, 0.0009) and `4|d|a|3|h` (0.0001, 0.0004) with |value/se| below 1: both cards say 不显著, which agrees with Table 6 and the text; the other entries are robust standard errors above the ratio 1.
