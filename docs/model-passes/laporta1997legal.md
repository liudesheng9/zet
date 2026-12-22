# Post-Digest Model Passes Report: `laporta1997legal`

- Owner: Xingtong Chen
- Generated: 2026-12-22 02:32 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 10 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-21)

Backup: `D:\zt\backups\zt-before-econ20-organize-20261221.sqlite3`. Work files: `D:\zt-digest\_post\econ20\laporta1997legal\` (`c1.json`, `b1.ops`, `leads.json`, `edits.json`).

Source divisions (`book.zh.md`): 摘要 and the untitled introduction, I. 数据, II. 结果 (A. 数据呈现, B. 回归分析, C. 谁获得了外部融资？), III. 结论. No appendix.

Final top line (138 Cards before, 139 now; the new Card is the §I lead `/2`):

| Card | Division | Cards |
|---|---|---|
| `/1` | 引言, with 摘要 `/1\|c` and the structure Card `/1\|j` | 6 |
| `/2` | I. 数据, with the empirical model `/2\|b` | 40 |
| `/3` | II. 结果: A `/3\|a`, B `/3\|b`, C `/3\|c` | 40 |
| `/4` | III. 结论 | 1 |
| `/5` | 术语表 | 38 |
| `/6` | 参考文献 | 13 |

Crossers (old digest groups):

- Group 1 held the introduction, §I and §II.A. The introduction chain stayed under `/1`. The §I chain and the model went under a new §I Card. The §II.A chain went to §II as subsection A, with the five §II.A Findings beside the two Table II notes.
- Group 2 held §II.B, §II.C and §III. Its head became the §II lead. The §II.C chain became subsection C. The conclusion Card went to the top line as §III. The 21 §II.B Findings went beside the Table III, IV, V and VI notes that report them.
- The Table III note (`/3|a|2|a`) stands beside the §II.A note that discusses Table III, because the text discusses Table III at the end of §II.A. The table itself is printed in §II.B. This call could go the other way.

Model after the move: `/2|b` (empirical, level 3; old `1|d`), filed under §I where its data and variables start.

Leads, all by rewrite: `/1` (引言), `/3` (§II, with 小节索引), the structure Card `/1|j`, and the root index. The new §I Card `/2` was written as a summary. Titles with the source label: `/3|a`, `/3|b`, `/3|c`, `/4`. One sentence made false by the move was corrected in `/3|a|2` ("后续小组的卡片" now links the Table III note).

Source corrections: none. No number or sign in a non-model Card contradicts the source. The digest's own notes on misprints in Tables III, IV and VII stay as they were.

Gates: `check.mjs` prints only "138 Cards before, 139 now". `zt-check --tree laporta1997legal`: "no fault". `term-link -Step relink`: 1 Card changed, 11 Links added. The `-PlanOnly` run gives `complete` true, `cards_changed` 0, `cards_refused` 0. No broken Link names this key.

Later fix (same day): the source lines of the 26 Findings linked the old group Cards (`/1` or `/2` before the move). They now link the Literature Card, for example `来源：[[laporta1997legal]] §II.B`. The gates were run again after this fix.

**Cited Links (2026-12-21).** The 另见 Links of the Cited list now point at the Card that holds the cited passage (map: `D:/zt-digest/_post/econ20/cited/laporta1997legal/map.json`; the line numbers are those of the bilingual source file that the Cited plan read). 31 place lines in 11 Cited Cards retargeted, 0 kept, 0 without a line number; Term Cards carry no such Links. 4 place lines carry no 另见 Link and were left as they are. Gates: term-link relink then -PlanOnly cards_changed 0, complete true, cards_refused 0; zt-check --tree no fault.

**Cited Links added (2026-12-22).** 4 place lines in 2 Cited Cards had no 另见 Link. Each now ends with `另见 [[laporta1997legal/…]]` to the Card that holds the cited passage, taken from the same line-to-Card map as the retargeting. Backup `D:\zt\backups\zt-before-econ20-citedadd-20261222.sqlite3`. Gates: `zt-check --tree` no fault; term-link -PlanOnly cards_changed 0, complete true, cards_refused 0.

## Post-digest Stage 2: illustrate (2026-12-21)

N/A: the book has no formal Model Card (its models are concept or empirical models), so Stage 2 does not apply.

## Claude's explanation cards (2026-12-21)

Backup: `D:\zt\backups\zt-before-econ20-explain-20261221.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|b` | empirical | `2\|b\|c` | 1 | 4 |

6 cards in all. Gate: `explain-model.mjs check` 1 models, 6 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.
