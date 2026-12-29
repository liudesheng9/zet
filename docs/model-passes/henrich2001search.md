# Post-Digest Model Passes Report: `henrich2001search`

- Owner: Xingtong Chen
- Generated: 2026-12-28 06:24 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=2, same_true=0, synced_terms=0 / 12 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-organize-20261228.sqlite3`. Work folder `D:\zt-digest\_post\helium40\henrich2001search\`.

**Source divisions** (`book.zh.md`): introduction (no heading, no abstract), 一、证据, 二、什么解释了群体层面的差异？, 三、讨论, 四、结论, 参考文献. No subsections.

**Final top line** (Cards in each top branch): `/1` 引言 (4), `/2` 一、证据 (43, with the Model Card `/2|b`, 26 Cards), `/3` 二、群体层面差异的解释 (30, with the Model Cards `/3|b`, 17 Cards, and `/3|c`, 5 Cards), `/4` 三、讨论 (4), `/5` 四、结论 (1), `/6` 术语表 (37), `/7` 参考文献 (6). 124 Cards before, 126 now: the two new summary Cards of §一 and §二.

**Crossers.** Group 1 held the introduction, §一 and §二 in one Direct chain, with all 17 Findings and three Model Cards appended: §一 (`1|c|2`–`1|c|5`) and §二 (`1|c|6`–`1|c|7`) became their own top Cards. Each Finding now stands beside the note that reports it (Table 1 offers, rejections, public-goods and dictator games in §一; the regression and the everyday analogies in §二, by source line, so the Orma 58% and Aché 94% Findings joined the §二 analogy note). Group 2 held §三 and §四: §四 (`2|a|3`) became its own top Card.

**Model placement (a call that could go the other way).** The experiment model `/2|b` cites `sections/s01.md:11-13` (the introduction's summary of results) as its first source, but its data, design and estimates are the §一 games and Table 1, so it is filed under §一. The regression model `/3|b` and the conceptual model `/3|c` start in §二.

**Leads.** demote: §一 (new summary `/2`, the old head opens the chain at `/2|a`), §二 (new summary `/3`, old head `/3|a` keeps its three Findings). rewrite: `/1` 引言, `/4` §三, the structure Card `/1|x`, the root index. The §四 Card and the §二 summary got clean titles. No source corrections were needed.

**Gates.** `check.mjs`: top line as above, only "124 Cards before, 126 now". `zt-check --tree henrich2001search`: no fault. `term-link -Step relink`, then `-PlanOnly`: cards_changed 0, complete true, cards_refused 0.

**Cited Links (2026-12-28).** The `第 n 行` numbers count lines of the bilingual source file (scholar file 5373). 14 place lines in 5 Cited Cards retargeted (introduction lines to `/1|c` and `/1|c|1`, the Table 1 comparison to `/2|a|1`, the §三 lines to `/4|a|1` and `/4|a|2`), 0 kept, 0 without a line number. `addlink.mjs plan`: 0 lines without a `另见` Link. Gates afterwards: relink and `-PlanOnly` cards_changed 0, complete true, cards_refused 0; `zt-check --tree`: no fault.

## Claude's explanation cards (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-explain-20261228.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|b` | empirical | `2\|b\|c` | 1 | 3 |
| `3\|b` | empirical | `3\|b\|c` | 1 | 2 |
| `3\|c` | concept | `3\|c\|b` | 0 | 1 |

11 cards in all. Gate: `explain-model.mjs check` 3 models, 11 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Left as it is:** `2|b|a|3|b` and `2|b|a|3|c`: Table 1 prints mean offers (0.26 Machiguenga, 0.58 Lamelara), modes and rejection rates, with no standard error or test statistic, so "表中没有给出" is right.
