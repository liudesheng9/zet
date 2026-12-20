# Post-Digest Model Passes Report: `katz1992changes`

- Owner: Xingtong Chen
- Generated: 2026-12-19 21:38 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=3 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=5, same_true=0, synced_terms=0 / 27 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ10-organize-20261219b.sqlite3`. Work files: `D:\zt-digest\_post\econ10\katz1992changes\` (`a.ops`, `b.ops`, `leads.json`, `calls.json`).

Source divisions: I Introduction, II The Data, III Changes in Real and Relative Wages 1963–1987, IV A Simple Supply and Demand Framework (A, B, C), V Measuring Changes in the Relative Demand for Labor (A, B, C), VI Understanding Changes in Education and Experience Differentials (A, B), VII Conclusion.

Final top line (Cards with their branches; 346 Cards before, 347 now, the one new Card is the §III lead):

| Card | Division | Cards |
|---|---|---|
| `/1` | I 引言, with 摘要 and the structure Card `/1\|r` | 6 |
| `/2` | II 数据 | 4 |
| `/3` | III 工资变化 | 40 |
| `/4` | IV 供给与需求框架 | 68 |
| `/5` | V 需求变化 | 63 |
| `/6` | VI 教育与经验差异 | 76 |
| `/7` | VII 结论 | 1 |
| `/8` | 术语表 | 63 |
| `/9` | 参考文献 | 25 |

Crossers:

- Old group 1 held §I, §II and §III. §II became its own top Card from its first note, §III got a new summary Card, and §I with the abstract kept the old head.
- Old group 4 held §VI and §VII. The conclusion note became the top Card `/7`.
- The formal model at `/4|b|a` starts in §IV.A and also covers the index of §V.A. It stays whole under §IV.A, where it starts.

Models after the move: `/3|b` (level 2), `/4|b|a`, `/4|d|a`, `/5|c|a`, `/5|d|a`, `/6|a|a`, `/6|a|b`, `/6|b|a` (level 3). Formal models: `/4|b|a`, `/6|a|a`. Old addresses: `1|d`, `2|b`, `2|c`, `3|b`, `3|c`, `4|b`, `4|c`, `4|d`.

Leads, all by rewrite: `/1`, `/3` (new Card), `/4`, `/5`, `/6`, the structure Card `/1|r`, and the root index. Ten heads got a title with the source's number: `/2`, `/4|b`, `/4|c`, `/4|d`, `/5|b`, `/5|c`, `/5|d`, `/6|a`, `/6|b`, `/7`. Every Finding is a Side branch of the note that reports it.

Corrections: the source line of `/6|b|2|a` said §VII, and footnote 24 belongs to §VI.B. The source Links of the 12 Findings of §III now reach `/3`. The "另见" Links of 8 Cited Cards (16 lines) now reach `/2`, `/3` or `/7`.

Faults seen in model Cards, corrected on 2026-12-19 after a second check against `book.zh.md` (Tables III, VI and VII):

| Card | Field | Old | New |
| --- | --- | --- | --- |
| `/4|d|a` | value of the detrended 1985 against 1980 estimate | 0.1421 | 0.0138 |
| `/4|d|a` | note under the table | the script took the value of the upper panel | the actual value at the same place in the upper panel is 0.1421 |
| `/5|c|a` | women college graduates, overall index 1967–1987 | 16.5 | 20.8 |
| `/5|d|a` | female dropouts, equal allocation 1979–1985 | −0.63 | −2.22 |
| `/5|d|a` | female dropouts, production worker allocation 1979–1985 | −1.48 | −4.00 |

Finding to estimate Links:

| Finding | Old 依赖 target | New 依赖 target | Change of the Link back |
| --- | --- | --- | --- |
| `/3|a|2|e` (young workers' wage ratio 1.82) | `/3|b|a|4|d` (overall 90–10 gap) | `/3|b|a|3|c` (figure I, which gives 1.44 and 1.82) | the 对应 line of `/3|b|a|4|d` now names `/3|a|5` |
| `/4|d|b` (five of six inner products negative) | `/4|d|a|a|5|b` (1985 against 1965, 0.3813) | `/4|d|a|a|5|d` (1980 against 1970, which states the five of six) | the 对应 line moved from `/4|d|a|a|5|b` to `/4|d|a|a|5|d` |

Two other Links were suspected and are kept. `/4|c|a` rests on `/4|d|a|a|4|b`, whose text gives the same 13.0% to 26.3%. `/6|a|3|a` rests on `/6|a|b|a|4|b`, whose text gives the same slope 0.045 and t = 41.5.

Gates: `check.mjs` reports no fault, only "346 Cards before, 347 now". `zt-check --tree` says "no fault". `term-link` plan: `complete` true, `cards_changed` 0, `cards_refused` 0. No broken Link names this key.

## Post-digest Stage 2: illustrate (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ10-illustrate-20261219.sqlite3`. Skill `zt-model-illustrate`, all axis charts by the kit's `plot()`.

| Head | Module | Figures | 直觉 |
| --- | --- | --- | --- |
| `/4|b|a` | `modules\katz1992changes-4_b_a.mjs` | 6: the Model Card (4 parts) and settings `|a`, `|a|b`, `|a|c`, `|a|d`, `|a|e` | 5, written by the digest, read and kept |
| `/6|a|a` | `modules\katz1992changes-6_a_a.mjs` | 4: the Model Card (3 parts), settings `|a`, `|a|b`, and `|a|1|b|a` | 2, written by the digest, read and kept |

- `/4|b|a` part 3: demand and supply in logs with sliders for the supply shift and the demand shift. Two read-outs give the products that the tests (4) and (5) sign. A second plot shows the downward bias of ΔD. The elasticity 1.4 is illustrative. Part 4 plots the 20 inner products of Table III.
- `/6|a|a` part 3: demand curves through the 1971, 1979 and 1987 points of Table VIII with a slider for the elasticity, and the implied demand shift as a function of the elasticity against the measured 10.2 and 9.9. The implied shifts are computed from (18) and Table VIII (26.1 and 43.5 at 1.41). The caption says that the paper does not print them.
- `/6|a|a|a|1|b|a`: the digest's hand-drawn chart is rebuilt with d3 axes. The message is the same: the shift is 3 at elasticity 0.5 and 6 at elasticity 2.

Gates: `zt-check --model … --charts`: "6 chart(s) in 24 card(s); 0 lint fault(s); 0 card(s) without a figure; 0 card(s) without a full 直觉" and "4 chart(s) in 12 card(s)" with the same zeros. `verify.mjs`: 0 render failures in both themes. `qa-box.mjs`: 0 faulty of 10 charts. `zt-check --model --skip-shared`: faults 0 for both heads. `zt-check --tree`: "no fault". `check-settings`, `check-model --stage final` and `check-network` pass. `check-premises` lists 5 hits for `/4|b|a` and 1 for `/6|a|a`. All six are in text of the digest outside the figures: pointers to a later result or to footnote 14. They are left. `term-link`: relink and plan both give `complete` true, `cards_changed` 0, `cards_refused` 0. No broken Link names this key.

## Claude's explanation cards (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ10-explain-20261219.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `/3|b` | empirical | `/3|b|c` | 1 | 4 |
| `/4|b|a` | formal | `/4|b|a|c` | 9 | 1 |
| `/4|d|a` | empirical | `/4|d|a|c` | 2 | 4 |
| `/5|c|a` | empirical | `/5|c|a|c` | 2 | 4 |
| `/5|d|a` | empirical | `/5|d|a|c` | 2 | 2 |
| `/6|a|a` | formal | `/6|a|a|c` | 3 | 2 |
| `/6|a|b` | empirical | `/6|a|b|c` | 1 | 5 |
| `/6|b|a` | empirical | `/6|b|a|c` | 1 | 4 |

55 cards in all. Gate: `explain-model.mjs check` 0 faults; term-link plan: no change; `zt-check --tree` "no fault"; the formal models' other checks as before.

Optional parts without a card, with the reason:

- `/3|b|a|2|a`: the 90–10 gap is read in the card of katz1992changes/3|b|a|4|b, which says what it measures and why it is used instead of the variance
- `/3|b|a|2|b`: the same gap on raw wages, read in the card of katz1992changes/3|b|a|4|d
- `/4|d|a|a|3|b`: a descriptive fit whose slopes the source does not print; the sign test is explained at katz1992changes/4|d|a|a|3
- `/5|c|a|a|3|a`: equation (14) on 50 industries, read with katz1992changes/5|c|a|a|3 and katz1992changes/5|c|a|a|3|b
- `/6|a|b|a|3|a`: the equivalence weights are explained at katz1992changes/6|a|a|a|b
- `/6|a|b|a|3|b`: equation (18) is explained at katz1992changes/6|a|a|a|1|a and its series at katz1992changes/6|a|b|a|5|d
- `/6|a|b|a|3|c`: the supply trend 0.045 is read in the card of katz1992changes/6|a|b|a|4|b
- `/6|b|a|a|2|a`: adds one regressor to the baseline; its coefficient and reason are explained at katz1992changes/6|b|a|a|4|c and katz1992changes/6|b|a|a|1|b
- `/6|b|a|a|2|b`: weight construction; the weights that matter are read in the card of katz1992changes/6|b|a|a|3|b

Statements of the digest's own cards found wrong or doubtful while writing, then checked against the paper on 2026-12-19 (backup `D:\zt\backups\zt-before-econ10-corrections-20261219.sqlite3`):

- **Corrected:** `/5|c|a` and `/5|d|a` cited sections IV.B and IV.C; they are V.B and V.C.
- **Corrected:** the title of `/5|d|a|a|3|c|a` said 2–3 times for all groups; the eight ratios run from 1.2 to 6.0.
- **The paper's own statement, note added:** "about one third" in `/6|a|b|a|5`, `|b` and `|c`. Table VIII gives 24–29% for σ between 4 and 0.5.
- **The paper's own statement, note added:** the within-industry change of college graduates accelerated. Table VI shows it for men only in the 1980s; `/5|c|a|a|5` and `/8|ap` say so.
- **The paper's own statement, note added:** a larger σ means larger swings in D(t). `/6|a|a` and `/6|a|a|a|1` now use the wording of the result card `/6|a|a|a|1|b` or name its extra condition.
