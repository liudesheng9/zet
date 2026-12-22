# Post-Digest Model Passes Report: `laporta1999corporate`

- Owner: Xingtong Chen
- Generated: 2026-12-22 02:31 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 23 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-21)

Backup: `D:\zt\backups\zt-before-econ20-organize-20261221.sqlite3`. Work files: `D:\zt-digest\_post\econ20\laporta1999corporate\` (`b1.ops`, `leads.json`, `edits.json`).

Source divisions (`book.zh.md`): 摘要 and 导言, I. 数据 (A. 数据库构建, B. 变量定义, C. 所有权结构案例), II. 结果 (A. 谁拥有企业？, B. 企业如何被拥有？, C. 替代性假说), III. 结论, 附录. Tables IV to VIII are printed inside §II.B and §II.C.

Final top line (326 Cards before and after; no new Card):

| Card | Division | Cards |
|---|---|---|
| `/1` | 引言, with 摘要 `/1\|c`, the concept model `/1\|d` and the structure Card `/1\|e` | 19 |
| `/2` | I. 数据: A `/2\|a`, B `/2\|b`, C `/2\|c`, model `/2\|d` | 80 |
| `/3` | II. 结果: A `/3\|a`, B `/3\|b`, C `/3\|c` | 69 |
| `/4` | III. 结论 | 5 |
| `/5` | 附录 | 2 |
| `/6` | 术语表 | 87 |
| `/7` | 参考文献 | 63 |

Crossers (old digest groups):

- Group 2 held §I.A, §I.B and §I.C in one Direct chain. The chain was cut into the three subsections.
- Group 3 held §II.A and the start of §II.B. The §II.A chain stayed. The §II.B start became subsection B, and the 17 §II.A Findings went beside the Table II and Table III notes that report them.
- Group 4 held the rest of §II.B (Tables V–VII) and the start of §II.C. The §II.B notes were joined to the end of the §II.B chain, with their 8 Findings beside the Table V, VI and VII notes. The §II.C note became subsection C. Its 4 Findings stand beside it. The group head was rewritten as the §III lead.
- Group 5 held the Table VIII part of §II.C, §III and the appendix. The Table VIII notes were joined to the §II.C chain, with their 9 Findings beside the notes that report them. The §III chain went under `/4`. The appendix note went under the old group head, which was rewritten as the 附录 Card.

Models after the move: `/1|d` (concept, level 1), `/2|d` (empirical, level 3). Both kept their addresses.

Leads, all by rewrite: `/1` (引言), `/2` (§I, with 小节索引), `/3` (§II, with 小节索引), `/4` (§III), `/5` (附录), the structure Card `/1|e`, and the root index. Titles with the source label: `/2|a`, `/2|b`, `/2|c`, `/3|a`, `/3|b`, `/3|c`. One sentence made false by the move was corrected in `/3|b|4` ("表本身位于下一组" now links the Table V note `/3|b|5`).

Source corrections: none. The digest's own note on the appendix table (the Spain row sums to 28, not 30) stays as it was.

Gates: `check.mjs` prints the top line and "no fault" (326 Cards before and after). `zt-check --tree laporta1999corporate`: "no fault". `term-link -Step relink` and the `-PlanOnly` run both give `complete` true, `cards_changed` 0, `cards_refused` 0. No broken Link names this key.

Later fix (same day): the source lines of the 38 Findings linked the old group Cards. They now link the Literature Card, for example `来源：[[laporta1999corporate]] §II.A`. The gates were run again after this fix.

**Cited Links (2026-12-21).** The 另见 Links of the Cited list now point at the Card that holds the cited passage (map: `D:/zt-digest/_post/econ20/cited/laporta1999corporate/map.json`; the line numbers are those of the bilingual source file that the Cited plan read). 142 place lines in 51 Cited Cards retargeted, 0 kept, 0 without a line number; Term Cards carry no such Links. 24 place lines carry no 另见 Link and were left as they are. Gates: term-link relink then -PlanOnly cards_changed 0, complete true, cards_refused 0; zt-check --tree no fault.

**Cited Links added (2026-12-22).** 24 place lines in 14 Cited Cards had no 另见 Link. Each now ends with `另见 [[laporta1999corporate/…]]` to the Card that holds the cited passage, taken from the same line-to-Card map as the retargeting. Backup `D:\zt\backups\zt-before-econ20-citedadd-20261222.sqlite3`. Gates: `zt-check --tree` no fault; term-link -PlanOnly cards_changed 0, complete true, cards_refused 0.

## Post-digest Stage 2: illustrate (2026-12-21)

N/A: the book has no formal Model Card (its models are concept or empirical models), so Stage 2 does not apply.

## Claude's explanation cards (2026-12-21)

Backup: `D:\zt\backups\zt-before-econ20-explain-20261221.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `1\|d` | concept | `1\|d\|b` | 0 | 1 |
| `2\|d` | empirical | `2\|d\|d` | 1 | 4 |

8 cards in all. Gate: `explain-model.mjs check` 2 models, 8 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `2|d|a|4|c`: the value was the t statistic -1.95, while the title claims a gap of about 21 percentage points. The value now reads -0.2059 (low-group mean 0.2733 minus high-group mean 0.4792, Table II Panel A), and the standard-error line says the table prints only the t statistic -1.95. The same t-as-value reading in `2|d|a|4|f` (-2.86; difference -0.2483), `2|d|a|5|f` (-2.53; difference -1.9573 percentage points, Table IV Cap = 20% V) and `2|d|a|6|c` (3.9725; difference 0.3274, Table VIII Panel A) is now labelled as a t statistic, with the mean difference added. In the Model Card `2|d` result table, row 4|c now shows -0.2059 with t = -1.95, and row 4|f shows t = -2.86 with the difference -0.2483.
- **Left as it is:** standard errors in the other 7 cards (`2|d|a|4|d`, `4|e`, `4|g`, `5|e`, `5|g`, `5|h`, `5|i`). Tables II-VIII print only group means and t statistics of mean-difference tests, with no standard error for any mean. (The four t-statistic cards are counted in the point above.)
