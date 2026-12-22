# Post-Digest Model Passes Report: `shleifer1997survey`

- Owner: Xingtong Chen
- Generated: 2026-12-22 02:31 UTC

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

## Post-digest Stage 1: literature organize (2026-12-21)

Backup: `D:\zt\backups\zt-before-econ20-organize-20261221.sqlite3` (taken by the main session). Scratch: `D:\zt-digest\_post\econ20\shleifer1997survey\`.

**Source divisions** (`book.zh.md`): 摘要 (holds the introduction); I. 代理问题 (A 合同, B 管理层自由裁量权, C 激励合同, D 关于代理成本的证据); II. 无治理融资; III. 法律保护; IV. 大型投资者 (preamble, A 大股东, B 接管, C 大债权人); V. 大型投资者的成本; VI. 特定治理安排 (A 债务与股权的选择, B 杠杆收购, C 合作社与国有制); VII. 哪种体系是最好的？ (A 法律保护与大型投资者, B 治理体系的演化, C 什么样的大型投资者？); VIII. 结论; 参考文献.

**Final top line** (Cards per branch):

| Top | Division | Cards |
| --- | --- | --- |
| 1 | 摘要 | 5 |
| 2 | I. 代理问题 (4 subsections; model `2|e`) | 24 |
| 3 | II. 无治理融资 (model `3|b`) | 9 |
| 4 | III. 法律保护 | 10 |
| 5 | IV. 大型投资者 (preamble + 3 subsections; model `5|e`) | 24 |
| 6 | V. 大型投资者的成本 | 14 |
| 7 | VI. 特定治理安排 (3 subsections; models `7|d`, `7|e`) | 30 |
| 8 | VII. 哪种体系是最好的？ (3 subsections; model `8|d`) | 15 |
| 9 | VIII. 结论 | 3 |
| 10 | 术语表 | 89 |
| 11 | 参考文献 | 238 |

456 Cards before, 462 after: six new section Cards (§I, §II, §IV, §V, §VII, §VIII). No demotes. All six models are 5-Card conceptual models.

**Crossers and how they were settled.**
- Group 1 (old `1`) held 摘要, §I and §II: `1|c..1|c|2` stay under the old lead, rewritten as the 摘要 Card; the §I chain was cut at its subsection bounds into four Side branches of a new §I lead (I.A `2|a`, I.B `2|b..2|b|1`, I.C `2|c..2|c|1`, I.D `2|d..2|d|2`) with the agency model → `2|e`; `1|c|11..1|c|12` and the no-governance model → new §II Card.
- Group 2 (old `2`) held §III, §IV and §V: `2|a..2|a|6` stay under the old lead, rewritten as the §III Card (now `4`); a new §IV lead takes the preamble `5|a` and IV.A `5|b..`, IV.B `5|c..`, IV.C `5|d..` and the large-investor model `5|e` (it starts in §IV); `2|a|15..2|a|20` → new §V Card.
- Group 3 (old `3`) held §VI, §VII and §VIII: the old lead, rewritten, is the §VI lead with VI.A `7|a..7|a|8`, VI.B `7|b`, VI.C `7|c..7|c|2` and the two models after them; VII.A/B/C and the comparison model → new §VII lead; `3|a|20..3|a|21` → new §VIII Card.
- Findings moved beside the notes that report them: pay-performance → `2|c|1`; takeover resistance → `2|d|1`; block premium, voting premiums, Russian discounts → `2|d|2`; junk bonds → `3|a|1`; Germany 80% → `5|b|1`; German/Japanese/US large-shareholder studies → `5|b|1|a`; profit and stake (inverted U) → `6|a|1|b`; German bank proxy votes → `6|a|5`; LBO premium and profits → `7|b`; privatization → `7|c|2`; Japanese main banks → `8|c|1`.

**Leads written** (all `rewrite`): `1` 摘要, `2` §I (小节索引), `3` §II, `4` §III, `5` §IV (小节索引), `6` §V, `7` §VI (小节索引), `8` §VII (小节索引), `9` §VIII, structure Card `1|p` and the root index rewritten to the new top line.

**Source corrections**: none needed. Checked against the source: pay-performance about $3 per $1000, voting premiums (Israel 45.5%, Sweden 6.5%, Milan 82%), Russian 99% discount and under 5 cents a barrel, Germany about 80%, Deutsche Bank 47.2%.

**Gates**: `check.mjs` prints only the top line and `456 Cards before, 462 now`; `zt-check --tree shleifer1997survey`: no fault; `term-link relink`: cards_changed 1, complete true, refused 0; PlanOnly: cards_changed 0, complete true, cards_refused 0.

**Cited Links (2026-12-21).** The 另见 Links of the Cited list now point at the Card that holds the cited passage (map: `D:/zt-digest/_post/econ20/cited/shleifer1997survey/map.json`; the line numbers are those of the bilingual source file that the Cited plan read). 205 place lines in 90 Cited Cards retargeted, 0 kept, 1 without a line number; Term Cards carry no such Links. The line without a line number is prose in 11|fp that names source lines, not a Link; kept. 440 of the 645 place lines carry no 另见 Link and were left as they are. Gates: term-link relink then -PlanOnly cards_changed 0, complete true, cards_refused 0; zt-check --tree no fault.

**Cited Links added (2026-12-22).** 440 place lines in 175 Cited Cards had no 另见 Link. Each now ends with `另见 [[shleifer1997survey/…]]` to the Card that holds the cited passage, taken from the same line-to-Card map as the retargeting. Backup `D:\zt\backups\zt-before-econ20-citedadd-20261222.sqlite3`. Gates: `zt-check --tree` no fault; term-link -PlanOnly cards_changed 0, complete true, cards_refused 0.

## Post-digest Stage 2: illustrate (2026-12-21)

N/A: the book has no formal Model Card (its models are concept or empirical models), so Stage 2 does not apply.

## Claude's explanation cards (2026-12-21)

Backup: `D:\zt\backups\zt-before-econ20-explain-20261221.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|e` | concept | `2\|e\|b` | 0 | 1 |
| `3\|b` | concept | `3\|b\|b` | 0 | 1 |
| `5\|e` | concept | `5\|e\|b` | 0 | 1 |
| `7\|d` | concept | `7\|d\|b` | 0 | 1 |
| `7\|e` | concept | `7\|e\|b` | 0 | 1 |
| `8\|d` | concept | `8\|d\|b` | 0 | 1 |

12 cards in all. Gate: `explain-model.mjs check` 6 models, 12 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **The paper's own statement, note added:** `5|e|a|3`: the survey itself (Section V, book.zh.md:239; English 'cash flow ownership of the largest shareholders … rises in the range of ownership between 0 and 5 percent, and falls afterwards') describes Morck, Shleifer and Vishny (1988b) this way. The card now attributes the sentence to the book ('本书称') and adds a short note that MSV 1988 uses combined board-member holdings and finds Q rising over 0–5%, falling over 5–25% and rising slightly above 25% (as in morck1988management/2|b|a|4). The same note was added to the finding card `6|a|1|b|a` in its 局限 line; the literature note `6|a|1|b` reports the paper faithfully and already carries cross-book links to the three-segment result.
