# Post-Digest Model Passes Report: `morck1988management`

- Owner: Xingtong Chen
- Generated: 2026-12-22 02:32 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 18 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-21)

Backup: `D:\zt\backups\zt-before-econ20-organize-20261221.sqlite3` (taken by the main session). Scratch: `D:\zt-digest\_post\econ20\morck1988management\`.

**Source divisions** (`book.zh.md`): 摘要; 1. 引言; 2. 董事会持股与市场估值; 3. 董事会的构成; 4. 结论; 参考文献. No section has subsections.

**Final top line** (Cards per branch):

| Top | Division | Cards |
| --- | --- | --- |
| 1 | 1. 引言 (with 摘要; conceptual model `1|d`, 5 Cards) | 17 |
| 2 | 2. 董事会持股与市场估值 (empirical model `2|b`, 53 Cards) | 85 |
| 3 | 3. 董事会的构成 | 19 |
| 4 | 4. 结论 | 8 |
| 5 | 术语表 | 52 |
| 6 | 参考文献 | 25 |

205 Cards before, 207 after: two new section Cards (§2, §4). No demotes.

**Crossers and how they were settled.**
- Group 1 (old `1`) held 摘要, §1 and §2 in one chain: `1|c..1|c|6` (摘要, §1) stay under the old lead, rewritten as the §1 Card; `1|c|7..1|c|23` (§2) moved as one chain under a new §2 Card, with the empirical model (old `1|e`, starts in §2) → `2|b`. The conceptual model `1|d` (§1 and §4) stays under §1, where it starts.
- Group 2 (old `2`) held §3 and §4: `2|a..2|a|4` stay under the old lead, rewritten as the §3 Card (now `3`); `2|a|5..2|a|9` (§4) moved under a new §4 Card.
- Findings moved beside the notes that report them: 摘要 Finding → `1|c|b`; Table 2 slopes (old `1|g..1|i`) → `2|a|8|a..c`; profit-rate Finding → `2|a|15|a`; the three Findings on the 85 excluded firms → `2|a|2|b|a..c` (footnote 3); OFFICER/OUTBOARD statistics → `3|a|1|b..d`; Table 5 slopes → `3|a|2|a..f`; founder effects → `3|a|4|a..b`; the 0.3 rise in $Q$ → `4|a|b`.

**Leads written** (all `rewrite`): `1` §1, `2` §2, `3` §3, `4` §4, structure Card `1|n` and the root index rewritten to the new top line.

**Source corrections**: none needed. Checked against the source: Table 2 (6.17, -1.60, 0.794; t 3.02, -2.51, 1.96 at the 90% mark; profit rate 0.328, N 315), the excluded firms (12.0% vs 10.6%, 25% vs 24%), the CDE 0.2% cut-off.

**Gates**: `check.mjs` prints only the top line and `205 Cards before, 207 now`; `zt-check --tree morck1988management`: no fault; `term-link relink`: cards_changed 0, complete true, refused 0; PlanOnly: cards_changed 0, complete true, cards_refused 0.

**Cited Links (2026-12-21).** The 另见 Links of the Cited list now point at the Card that holds the cited passage (map: `D:/zt-digest/_post/econ20/cited/morck1988management/map.json`; the line numbers are those of the bilingual source file that the Cited plan read). 74 place lines in 23 Cited Cards retargeted, 0 kept, 0 without a line number; Term Cards carry no such Links. Gates: term-link relink then -PlanOnly cards_changed 0, complete true, cards_refused 0; zt-check --tree no fault.

## Post-digest Stage 2: illustrate (2026-12-21)

N/A: the book has no formal Model Card (its models are concept or empirical models), so Stage 2 does not apply.

## Claude's explanation cards (2026-12-21)

Backup: `D:\zt\backups\zt-before-econ20-explain-20261221.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `1\|d` | concept | `1\|d\|b` | 0 | 1 |
| `2\|b` | empirical | `2\|b\|d` | 2 | 4 |

9 cards in all. Gate: `explain-model.mjs check` 2 models, 9 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** standard errors filled in 1 card: `2|b|a|4|f` said the value was 'a slight negative slope (exact value as typeset)' and pointed to the formula for the standard errors; it now gives the slope -0.005 (intercept 0.055) and '标准误：斜率 (0.014)，截距 (0.002)；t≈-0.36', from the displayed profit-rate equation in Section 3 (book.zh.md:252). The Model Card lists only the title, which already says -0.005.
