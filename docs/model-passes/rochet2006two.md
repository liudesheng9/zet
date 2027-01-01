# Post-Digest Model Passes Report: `rochet2006two`

- Owner: Xingtong Chen
- Generated: 2027-01-01 01:45 UTC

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

## Post-digest Stage 1: literature organize (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-organize-20270101.sqlite3` (taken by the main session). Scratch: `D:\zt-digest\_post\econ25\rochet2006two\`.

**Source divisions** (`book.zh.md`): 题录与摘要; 1 引言; 2 成员外部性与使用外部性 (图 1); 3 纯使用外部性 (preamble, 3.1, 3.2 with 3.2.1–3.2.2); 4 成员外部性 (4.1, 4.2); 5 在简单模型中整合使用外部性与成员外部性 (5.1 with 5.1.1–5.1.4, 5.2 with 图 2, 5.3, 5.4); 6 总结; 附录; 参考文献.

**Final top line** (Cards per branch):

| Top | Division | Cards |
| --- | --- | --- |
| 1 | 1 引言 (with 题录与摘要; structure Card `1|d`) | 7 |
| 2 | 2 成员外部性与使用外部性 | 3 |
| 3 | 3 纯使用外部性 (formal Model Card `3|b`, 23 Cards; §3.1 `3|c`, §3.2 `3|d`) | 32 |
| 4 | 4 成员外部性 (§4.1 `4|a`, §4.2 `4|b`) | 6 |
| 5 | 5 整合模型 (§5.1 `5|a` with formal Model Card `5|a|a|b`, 46 Cards; §5.2 `5|b` with formal Model Card `5|b|b`, 16 Cards; §5.3 `5|c`; §5.4 `5|d`) | 110 |
| 6 | 6 总结 | 2 |
| 7 | 附录 | 2 |
| 8 | 术语表 | 95 |
| 9 | 参考文献 | 46 |

300 Cards before, 304 after: four new division Cards (§2, §4, 附录, and the §3.2 lead `3|d`). No demotes in the leads.mjs sense: the §3.2 preamble note `3|d|a` became the first Side branch of the new §3.2 lead in the move batch.

**Crossers and how they were settled.** All five digest groups were crossers.
- Group 1 (old `1`) held 摘要, §1 and §2: 摘要/§1 (`1|c..1|c|4`) and the structure Card `1|d` stay under the old lead, rewritten as §1; §2 (old `1|c|5..1|c|6`) went under a new §2 Card.
- Group 2 (old `2`, now `3`) held §3 and §4.1 in one chain: the §3 preamble `3|a`, §3.1 (old `2|a|1` with its two Side notes, now `3|c`) and the Model Card (old `2|b`, now `3|b`; its source runs over §3 and §4, filed where it starts) stay under the old lead as §3; §3.2, §3.2.1, §3.2.2 (old `2|a|2`, `2|a|3`, `2|a|4`) went under a new §3.2 lead `3|d`; §4/§4.1 (old `2|a|5`) went under a new §4 Card.
- Group 3 (old `3`, now `5`) held §4.2 and §5.1: §4.2 (old `3|a..3|a|1`) went to §4 as `4|b`; the old lead became §5, and §5.1.1–§5.1.4 went under the old group-4 lead, which became the §5.1 lead `5|a`. The canonical Model Card (old `3|b`) starts in §5.1.1 and is now a Side branch of its head `5|a|a` → `5|a|a|b`.
- Group 4 (old `4`) held §5.2 and §5.3: its lead became the §5.1 lead (rewritten); §5.2 (old `4|a..4|a|6`) → `5|b`, with the competitive-bottleneck Model Card (old `4|b`) beside it → `5|b|b`; §5.3 (old `4|a|7..4|a|13`) → `5|c`.
- Group 5 (old `5`, now `6`) held §5.4, §6 and 附录: §5.4 (old `5|a..5|a|3`) → `5|d`; §6 (old `5|a|4`) stays under the old lead, rewritten as §6; 附录 (old `5|a|5`) went under a new 附录 Card.
- Footnotes filed away from their markers: footnote 26 (formula (15), §5.1.3; old `3|a|10|a` under §5.1.4) → beside the Armstrong note `5|a|c|1|a`; footnotes 37–38 (§5.2; old `4|a|7|a` under §5.3) → beside the exclusivity/tying note `5|b|6|a`.

**Leads written** (all `rewrite`): `1`–`7`, the §3.2 lead `3|d` and the §5.1 lead `5|a`; the root index and the structure Card `1|d` rewritten to the new top line. Subsection heads without subdivisions keep their note titles.

**Source corrections**: none. The competitive-bottleneck note `5|b|3` already carries two digest notes on internal inconsistencies of the source (the definition of $v$ and the closing sentence on who gets the larger share); the source text at §5.2 confirms both, so the Card stays as it is.

**Gates**: `check.mjs`: top line only, `300 Cards before, 304 now` (the four new division Cards); `zt-check --tree rochet2006two`: no fault; `term-link -Step relink`: cards_changed 0, complete true, cards_refused 0; `-PlanOnly`: cards_changed 0, complete true, cards_refused 0.

**Cited Links (2027-01-01).** The 另见 Links of the Cited list now point at the subsection Card that holds the cited passage (map: `D:/zt-digest/_post/econ25/cited/rochet2006two/map.json`, subsection level, 19 entries; the line numbers are those of the bilingual source file that the Cited plan read, scholar file 7005). 132 place lines read in 31 Cited Cards: 112 retargeted, 20 already on the right Card (§1), 0 kept as finer, 0 without a line number; Term Cards carry no such Links. `addlink.mjs plan`: 0 place lines without a 另见 Link. Gates: term-link relink then -PlanOnly cards_changed 0, complete true, cards_refused 0; zt-check --tree no fault.

## Post-digest Stage 2: illustrate (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-illustrate-20270101.sqlite3` (taken by the main session). Every render ran through `D:/zt-digest/_post/econ25/renderrun.mjs`, every write through `lockrun.mjs`.

| Head | Module | Figures | 直觉 |
| --- | --- | --- | --- |
| `3\|b` (price-structure neutrality) | `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\rochet2006two-3_b.mjs` | 4: Model Card (3 parts), `3\|b\|a`, `3\|b\|a\|b`, `3\|b\|a\|c` | 3 existing (`\|a`, `\|a\|b`, `\|a\|c`) read and kept |
| `5\|a\|a\|b` (canonical monopoly platform) | `…\modules\rochet2006two-5_a_a_b.mjs` | 6: Model Card (3 parts), `\|a`, `\|a\|b`, `\|a\|c`, `\|a\|d`, `\|a\|e` | 5 existing (`\|a`, `\|a\|b`, `\|a\|c`, `\|a\|d`, `\|a\|e`) read and kept |
| `5\|b\|b` (competitive bottleneck) | `…\modules\rochet2006two-5_b_b.mjs` | 3: Model Card (3 parts), `\|a`, `\|a\|b` | 3 existing (`\|a`, `\|a\|b`, `\|a\|c`) read and kept |

13 figures, 0 new 直觉 (all 11 owned setting/assumption/definition Cards already had a full, correct 直觉). No digest chart existed in these models. Formal axis charts computed from the models' own formulas: `3|b` the fee shift $\Delta a$ (fees, price $p+\Delta a$, both net surpluses flat; 示意 values); `5|a|a|b` the seesaw from formula (9) with uniform $b^i$ on $[0,\bar b^i]$ (示意 values) and the double-auction $\mathrm{v}(a)$ from the paper's uniform $[0,1]$ case with $c$ on a slider (peak at $a^*=c-\frac14$); `5|b|b` $a^B=b^B$, $a^S=c-b^B$ and seller net $v-c$ against $b^B$ at fixed $v$, $c$ (示意), with the card's corrected condition $v-c>I^S$ on a number line.

Gates: `zt-check --model <head> --charts`: 4/6/3 charts, 0 lint faults, 0 Cards without a figure, 0 without a full 直觉 (all three heads); `verify.mjs --model <head>`: 0 lint faults, 0 render failures, 0 missing, light and dark (all three); `qa-box.mjs --key rochet2006two`: 0/13 charts faulty; `check-settings.mjs <head>`: `settings: all in the setting part, as a dependency tree` (advice lines only, in chapter text that predates this pass); `term-link -Step relink` then `-PlanOnly`: cards_changed 0, complete true, cards_refused 0.

## Claude's explanation cards (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-explain-20270101.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `3\|b` | formal | `3\|b\|c` | 1 | 5 |
| `5\|a\|a\|b` | formal | `5\|a\|a\|b\|c` | 13 | 1 |
| `5\|b\|b` | formal | `5\|b\|b\|c` | 2 | 2 |

27 cards in all. Gate: `explain-model.mjs check` 3 models, 27 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `3|b|a`: 设定卡无展示式，只列出使用费与成员费两类收费，其区分已在直觉卡与定义 1 的解读中说明。
- `3|b|a|b`: 假设 1（成员资格给定）无展示式，作用已在直觉卡与定义 1 的解读中说明。
- `5|a|a|b|a|b`: 假设 1（无支付、交易量 N^B N^S）无展示式，其作用在式 (1) 的解读中说明。
- `5|a|a|b|a|d`: 假设 3（事后独立抽取、递增风险率）无展示式，其作用在式 (18) 与命题 2 的解读中说明。
- `5|b|b|a`: 设定卡无展示式，参与者与参数一目了然，已在直觉卡中使用。
- `5|b|b|a|b`: 假设 1（卖方单归属、买方多归属）无展示式，其作用在直觉卡与均衡定义的解读中说明。
