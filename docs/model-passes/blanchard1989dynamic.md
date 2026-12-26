# Post-Digest Model Passes Report: `blanchard1989dynamic`

- Owner: Xingtong Chen
- Generated: 2026-12-26 08:29 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `zero_move_hygiene` | reasons=['zero_move_hygiene'] |
| Step 7b Stage 4 Import | `ok` | rounds=1 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 10 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Escalations / Handoffs (`post_digest_handoff.json`)

- `{"key": "blanchard1989dynamic", "stage": "post-import", "head": "blanchard1989dynamic/1|e", "manual": [{"kind": "copy", "from": "blanchard1989dynamic/1|e|a|1|a", "target": "blanchard1989dynamic/1|d|a", "fix": "blanchard1989dynamic/1|e|a|1|a corresponds to blanchard1989dynamic/1|d|a of another model: if it restates it, import blanchard1989dynamic/1|d|a and keep in blanchard1989dynamic/1|e|a|1|a only what this model changes: a variant that rests on it (依赖 [[blanchard1989dynamic/1|d|a]]) and says how it differs (放宽 [[blanchard1989dynamic/1|d|a]] for a relaxed assumption, 特例 for a special case)"}, {"kind": "copy", "from": "blanchard1989dynamic/1|e|a|1|c", "target": "blanchard1989dynamic/1|d|a", "fix": "blanchard1989dynamic/1|e|a|1|c corresponds to blanchard1989dynamic/1|d|a of another model: if it restates it, import blanchard1989dynamic/1|d|a and keep in blanchard1989dynamic/1|e|a|1|c only what this model changes: a variant that rests on it (依赖 [[blanchard1989dynamic/1|d|a]]) and says how it differs (放宽 [[blanchard1989dynamic/1|d|a]] for a relaxed assumption, 特例 for a special case)"}]}`
- `{"key": "blanchard1989dynamic", "stage": "post-import", "head": "blanchard1989dynamic/1|e", "manual": [{"kind": "copy", "from": "blanchard1989dynamic/1|e|a|1|a", "target": "blanchard1989dynamic/1|d|a", "fix": "blanchard1989dynamic/1|e|a|1|a corresponds to blanchard1989dynamic/1|d|a of another model: if it restates it, import blanchard1989dynamic/1|d|a and keep in blanchard1989dynamic/1|e|a|1|a only what this model changes: a variant that rests on it (依赖 [[blanchard1989dynamic/1|d|a]]) and says how it differs (放宽 [[blanchard1989dynamic/1|d|a]] for a relaxed assumption, 特例 for a special case)"}, {"kind": "copy", "from": "blanchard1989dynamic/1|e|a|1|c", "target": "blanchard1989dynamic/1|d|a", "fix": "blanchard1989dynamic/1|e|a|1|c corresponds to blanchard1989dynamic/1|d|a of another model: if it restates it, import blanchard1989dynamic/1|d|a and keep in blanchard1989dynamic/1|e|a|1|c only what this model changes: a variant that rests on it (依赖 [[blanchard1989dynamic/1|d|a]]) and says how it differs (放宽 [[blanchard1989dynamic/1|d|a]] for a relaxed assumption, 特例 for a special case)"}]}`

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-organize-20261226.sqlite3`. Work folder `D:\zt-digest\_post\econ40\blanchard1989dynamic\`.

**Source divisions** (`book.zh.md`): 导言 (with the abstract), I. 识别, II. 解释, III. 估计, IV. 需求扰动与供给扰动的动态效应, V. 需求扰动与供给扰动的相对贡献 (A. 需求扰动与 NBER 经济周期, B. 方差分解), VI. 结论与拓展, 技术附录 (with its 证明 part).

**Final top line** (Cards per branch): `1` 导言 (6, holds the structure Card `1|f`) · `2` I. 识别 (29, formal model `2|b`) · `3` II. 解释 (22, formal model `3|b`) · `4` III. 估计 (59, empirical model `4|b`) · `5` IV. 动态效应 (12) · `6` V. 相对贡献 (21, `6|a` §V.A, `6|b` §V.B) · `7` VI. 结论与拓展 (4) · `8` 技术附录 (8) · `9` 术语表 (62) · `10` 参考文献 (30). 249 Cards before, 254 after (five new section Cards: §I, §II, §IV, §V, 技术附录).

**Crossers.** All three digest groups were crossers. Group 1 (导言, §I, §II) kept 导言 at `1`. Its §I notes (`1|c|3..1|c|5`) and model `1|d` went under a new §I Card. Its §II notes (`1|c|6..1|c|11`) and model `1|e` went under a new §II Card. Group 2 (§III to §V.A) kept §III at `4` with its notes, its model and the two §III findings. Its §IV notes (`2|a|3..2|a|6`) went under a new §IV Card, and its §V.A notes (`2|a|7..2|a|10`) opened the new §V Card as `6|a`. The note on Tables 2 and 2A (`2|a|11`) is printed at the end of §V.A but discussed in §V.B, so it joined the §V.B chain between the method note and the Table 2B/2C note. Group 3 (§V.B, §VI, appendix) kept §VI at `7`. Its §V.B notes became `6|b` and its appendix notes went under a new 技术附录 Card. The 17 findings moved beside the notes that report them (GNP growth and unemployment trend beside `4|a`, impulse responses beside `5|a` and `5|a|1`, Okun coefficients beside `5|a|3`, the two recessions beside `6|a|2`, variance shares beside `6|b|1`, `6|b|2`, `6|b|3`, the real-wage result beside `7|i|1`). The findings' source lines named the old group Cards (`[[…/2]] §IV`), which the moves made false: they now read `来源：[[blanchard1989dynamic]] §…`. Models stay whole: `2|b` (formal, starts in §I), `3|b` (formal, §II), `4|b` (empirical, §III–§V).

**Leads.** All `rewrite`: `1`, `4`, `7` (old group summaries) and the five new Cards `2`, `3`, `5`, `6` (with a 小节索引 of §V.A and §V.B), `8`. The root index and the structure Card `1|f` were rewritten to the eight divisions.

**Source corrections.** None needed.

**Gates.** `check.mjs`: top line as above, "249 Cards before, 254 now", no fault. `zt-check --tree blanchard1989dynamic`: no fault. `term-link relink`, then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2026-12-26).** Line numbers match the bilingual source of `cited/plan.json` (scholar file 6903). Map: 导言→`1`, §I→`2`, §II→`3`, §III→`4`, §IV→`5`, §V→`6`, §V.A→`6|a`, §V.B→`6|b`, §VI→`7`, 技术附录→`8`. 28 place lines retargeted, 52 already right, 0 without a line number, 12 Cards edited. No place line lacked a `另见` Link. Relink and `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0. `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-illustrate-20261226.sqlite3`. Heads: `blanchard1989dynamic/2|b` and `blanchard1989dynamic/3|b` (formal). Modules: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\blanchard1989dynamic-2_b.mjs` and `…\blanchard1989dynamic-3_b.mjs`. The empirical model `4|b` is not in this stage.

**`2|b`: 7 figures.** Model Card (three parts): the order of estimation (Wold representation, Cholesky factor $S$, rotation $V$ fixed by the long-run zero restriction, recovery of $A(j)$ and $e_t$); the causal structure (two orthogonal shocks, Wold innovations, $\Delta Y$ and $U$, long-run levels); robustness: an exact axis chart of $V_{21}=\delta/c_{12}^*$ and $1-V_{11}$ with a $c_{12}^*$ slider, and a table of the paper's three-shock counterexample (true $f_{d1},f_{d2},f_s$ against the recovered $e_d,e_s$). Setting cards: `|a` (structural MA (1) and the partial sum of $a_{11}(j)$), `|a|b` (schematic long-run responses of $Y$ and $U$), `|a|c` (Wold representation (2)), `|a|e` (schematic cumulative demand effect ending at 0 or $\delta$, and the deviation measure), `|a|f` (block system of $p_d$ and $p_s$ shocks), `|a|f|a` (table of conditions (i)–(vii)).

**`3|b`: 4 figures.** Model Card (three parts): the timing within a period and the order of solution; the causal structure of equations (3)–(8); exact impulse responses of the output level and of unemployment from the reduced form, with an $a$ slider. Setting cards: `|a` (equations (3)–(5) as chains), `|a|b` (random walks (7)(8) and $U\equiv\overline N-N$), `|a|c` (correlation table of the two innovations).

**直觉: 0 new.** Every setting, assumption and criterion card of both models already had a full digest **直觉**; all were kept. No digest chart existed.

**Gates.** `zt-check --model … --charts`: `2|b` 7 charts in 24 Cards, `3|b` 4 charts in 13 Cards, 0 lint faults, 0 Cards without a figure, 0 without a full 直觉. `verify.mjs --model`: both 0 lint faults, 0 render failures. `qa-box.mjs --key`: 0/11 charts faulty. `check-settings.mjs`: both all in the setting part, as a dependency tree. `term-link relink`, then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

## Claude's explanation cards (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-explain-20261226.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|b` | formal | `2\|b\|c` | 7 | 2 |
| `3\|b` | formal | `3\|b\|c` | 4 | 1 |
| `4\|b` | empirical | `4\|b\|d` | 1 | 5 |

23 cards in all. Gate: `explain-model.mjs check` 3 models, 23 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `2|b|a|b`: 长期零约束与正交性已在识别判据、恰好识别与 直觉 卡中逐条解读
- `3|b|a|c`: 冲击正交与序列不相关已在正交与传导的解读卡及随机游走解读卡中说明
- `4|b|a|3|a`: 无断点含趋势设定的作用已在基准规格与 97.9% 解读卡中比较（四种设定）
- `4|b|a|3|b`: 有断点无趋势设定的作用已在基准规格与 97.9% 解读卡中比较（四种设定）
- `4|b|a|3|c`: 无断点无趋势设定 (c) 的 38.9% 已在 97.9% 解读卡与 直觉 卡中写出
- `4|b|a|3|d`: 十二阶滞后复核已在基准规格解读卡与 直觉 卡中说明

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Left as it is:** standard errors in 3 cards (`4|b|a|5|b`–`5|d`): Table 1 prints only the estimated demand and supply innovations in percent (-1.8 for 1974-3 demand, -3.2 for 1980-2 demand, -1.7 for 1979-2 supply), with no standard error or t statistic, so the cards are right.
