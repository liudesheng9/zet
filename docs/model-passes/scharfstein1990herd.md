# Post-Digest Model Passes Report: `scharfstein1990herd`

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

Backup: `D:\zt\backups\zt-before-helium40-organize-20261228.sqlite3`. Work folder `D:\zt-digest\_post\helium40\scharfstein1990herd\`.

**Source divisions** (`book.zh.md`): title and abstract, introduction (no heading), §I 模型 (A 时序与信息结构, B 经理人目标), §II 羊群均衡 (A 与有效投资决策的比较, B 存在声誉关切时的均衡), §III 制衡力量, §IV 模型的含义 (A 企业投资, B 股票市场, C 企业内部决策), §V 结论 with the list of notation, 参考文献.

**Final top line** (Cards in each top branch): `/1` 引言 (5), `/2` §I 模型 (26, with the Model Card `/2|c`, 22 Cards), `/3` §II 羊群均衡 (12), `/4` §III 制衡力量 (3), `/5` §IV 模型的含义 (4), `/6` §V 结论 (1), `/7` 术语表 (48), `/8` 参考文献 (23). 121 Cards before, 123 now: the two new summary Cards of §I and §III.

**Crossers.** Group 1 held the introduction and §I: §I (`1|c|2`–`1|c|4` and the Model Card) went to its own top Card. Group 2 held §II and §III: §II.B (`2|a|1`–`2|a|6`) became a Side branch of §II, §III (`2|a|7`, `2|a|8`) its own top Card. Group 3 held §IV and §V: §IV.B and §IV.C became Side branches of §IV, §V (`3|a|3`, the conclusion with the list of notation) its own top Card.

**Leads.** rewrite: `/1` (introduction with the abstract), `/3` §II, `/5` §IV, the structure Card `/1|e`, the root index. demote: §I (new summary `/2`, the old head opens §I.A at `/2|a` with its Direct successor `/2|a|1`), §III (new summary `/4`, old head `/4|a` with `/4|a|1`). The §V Card got a clean title. No source corrections were needed.

**Gates.** `check.mjs`: top line as above, only "121 Cards before, 123 now". `zt-check --tree scharfstein1990herd`: no fault. `term-link -Step relink`, then `-PlanOnly`: cards_changed 0, complete true, cards_refused 0.

**Cited Links (2026-12-28).** The `第 n 行` numbers count lines of the bilingual source file (scholar file 7009), so `map.json` uses its headings. 50 place lines in 21 Cited Cards retargeted from the old group Cards to the subsection Cards (footnotes go to the Card that holds the footnote marker, for example footnotes 12 and 13 to §IV.C `/5|c`), 0 kept, 0 without a line number. `addlink.mjs plan`: 0 lines without a `另见` Link. Gates afterwards: relink and `-PlanOnly` cards_changed 0, complete true, cards_refused 0; `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-illustrate-20261228.sqlite3`. Agent ill-G1. Writes went through `D:/zt-digest/_post/helium40/lockrun.mjs`.

| Head | Module | Figures | New 直觉 |
|---|---|---|---|
| `scharfstein1990herd/2|c` | `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\scharfstein1990herd-2_c.mjs` | 6: Model Card (three-period order and each side's problem; causal graph from the common component v through the reputation posteriors (8)–(11) to herding; both sides of condition (14) against p with a theta slider, computed from (8)–(13), with the card's check point theta = 0.5, p = 0.8), `|a` (timing, signal table, mu_G and mu_B from (5)–(6) with p, q, alpha sliders), `|a|b`, `|a|c`, `|a|d`, `|a|e` (solution concept, optional) | 0 (all 直觉 from the digest kept) |

**Gates.** `zt-check --model scharfstein1990herd/2|c --charts`: 6 chart(s) in 22 card(s); 0 lint fault(s); 0 card(s) without a figure; 0 card(s) without a full 直觉. `verify.mjs`: 0 lint, 0 render failure(s). `qa-box.mjs --key scharfstein1990herd`: 0/6 charts faulty, 0 faults. `term-link relink` then `-PlanOnly`: cards_changed 0, complete true, cards_refused 0. `check-settings.mjs`: settings: all in the setting part, as a dependency tree.

## Claude's explanation cards (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-explain-20261228.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|c` | formal | `2\|c\|c` | 5 | 1 |

7 cards in all. Gate: `explain-model.mjs check` 1 models, 7 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.
