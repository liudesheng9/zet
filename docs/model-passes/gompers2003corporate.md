# Post-Digest Model Passes Report: `gompers2003corporate`

- Owner: Xingtong Chen
- Generated: 2026-12-22 02:32 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=20, same_true=2, synced_terms=0 / 42 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-21)

Backup: `D:\zt\backups\zt-before-econ20-organize-20261221.sqlite3` (taken by the main session). Scratch: `D:\zt-digest\_post\econ20\gompers2003corporate\`.

**Source divisions** (`book.zh.md`): 摘要; I. 引言; II. 数据 (A 公司治理条款, B 公司治理指数); III. 公司治理：实证关系 (A 描述性统计, B 股票收益率, C 企业价值, D 经营绩效); IV. 公司治理：三种假说; V. 公司治理：实证检验 (A 假说 I, B 假说 II, C 假说 III, D 讨论); VI. 结论; 附录 1：公司治理条款; 附录 2：回归变量定义; 参考文献.

**Final top line** (Cards per branch):

| Top | Division | Cards |
| --- | --- | --- |
| 1 | I. 引言 (with 摘要; conceptual model `1|b`, 5 Cards) | 14 |
| 2 | II. 数据 (A, B; model `2|c`, 38 Cards) | 56 |
| 3 | III. 实证关系 (A–D; models `3|e` 30, `3|f` 24, `3|g` 26 Cards) | 113 |
| 4 | IV. 三种假说 | 5 |
| 5 | V. 实证检验 (A–D; models `5|e` 19, `5|f` 22 Cards) | 77 |
| 6 | VI. 结论 | 2 |
| 7 | 附录 1：公司治理条款 | 6 |
| 8 | 附录 2：回归变量定义 | 7 |
| 9 | 术语表 | 110 |
| 10 | 参考文献 | 73 |

461 Cards before, 464 after: three new section Cards (§II, §VI, 附录 1). No demotes.

**Crossers and how they were settled.**
- Group 1 (old `1`) held 摘要, §I and §II: `1|c..1|c|4` stay under the old lead, rewritten as the §I Card; §II.A (`1|c|5..1|c|9`) and §II.B (`1|c|10..1|c|14`) became two Side branches of a new §II lead, with the G-index model (starts in §II.A) → `2|c`.
- Group 2 (old `2`, §III.A–C) became the §III lead: its one chain was cut into III.A `3|a`, III.B `3|b`, III.C `3|c`; §III.D (`3|a` of old group 3) joined as `3|d`; the models for III.B, III.C and III.D/V.A (old `2|b`, `2|c`, `3|c`) follow the subsections.
- Group 3 (old `3`) held §III.D, §IV, §V.A and §V.B: the old lead, rewritten, is the §IV Card with chain `4|a..4|a|3`; V.A (`5|a..5|a|4`, its head is the note on the §V overview and the state-law evidence: a tie, so it joins V.A, the later division) and V.B (`5|b..5|b|1`) moved under §V.
- Group 4 (old `4`) held §V.C, §V.D, §VI and 附录 1: the old lead, rewritten, is the §V lead (V.A, V.B, V.C `5|c`, V.D `5|d`, then models `5|e`, `5|f`); §VI (`6|a`) and 附录 1 (`7|a..7|a|2`) moved under new Cards.
- The three-hypothesis model (old `3|b`) starts in §I (`s01.md:19`) and is filed whole under §I as `1|b`. A call that could go the other way: its main text is §IV, whose lead links it.
- Findings moved beside the notes that report them: §I Tobin Q 11.4 → `1|a|3`; §II.A → `2|a`, `2|a|1`, `2|a|2`; §III.A → `3|a`; §III.B → `3|b|2`, `3|b|3`, `3|b|4`; §III.D → `3|d`; §V.A → `5|a|1`, `5|a|3`; §V.B → `5|b|1`; §V.C → `5|c`, `5|c|1`, `5|c|2`; 附录 1 → `7|a`.

**Leads written** (all `rewrite`): `1` §I, `2` §II (小节索引), `3` §III (小节索引), `4` §IV, `5` §V (小节索引), `6` §VI, `7` 附录 1, `8` 附录 2 (position line fixed), structure Card `1|c` and the root index rewritten to the new top line.

**Source corrections**: none needed. Checked against the source: 1500 firms, 24 provisions, 8.5% a year, 71 bp, 29 bp, 23.3% vs 14.0%, $-0.022$ to $-0.114$, 76 and 63 bp, 84.3%.

**Gates**: `check.mjs` prints only the top line and `461 Cards before, 464 now`; `zt-check --tree gompers2003corporate`: no fault; `term-link relink`: cards_changed 1, complete true, refused 0; PlanOnly: cards_changed 0, complete true, cards_refused 0.

**Cited Links (2026-12-21).** The 另见 Links of the Cited list now point at the Card that holds the cited passage (map: `D:/zt-digest/_post/econ20/cited/gompers2003corporate/map.json`; the line numbers are those of the bilingual source file that the Cited plan read). 198 place lines in 71 Cited Cards retargeted, 0 kept, 0 without a line number; Term Cards carry no such Links. Gates: term-link relink then -PlanOnly cards_changed 0, complete true, cards_refused 0; zt-check --tree no fault.

## Post-digest Stage 2: illustrate (2026-12-21)

N/A: the book has no formal Model Card (its models are concept or empirical models), so Stage 2 does not apply.

## Claude's explanation cards (2026-12-21)

Backup: `D:\zt\backups\zt-before-econ20-explain-20261221.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `1\|b` | concept | `1\|b\|b` | 0 | 1 |
| `2\|c` | empirical | `2\|c\|c` | 1 | 4 |
| `3\|e` | empirical | `3\|e\|c` | 1 | 3 |
| `3\|f` | empirical | `3\|f\|c` | 1 | 3 |
| `3\|g` | empirical | `3\|g\|c` | 1 | 3 |
| `5\|e` | empirical | `5\|e\|c` | 1 | 2 |
| `5\|f` | empirical | `5\|f\|c` | 1 | 2 |

31 cards in all. Gate: `explain-model.mjs check` 7 models, 31 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** standard errors filled in 4 cards (`5|e|a|4|b`-`4|e`). Each said 表中没有给出. Table XII prints, under the Mean row, the time-series standard errors (0.04), (0.40), (8.66) and (140.02), all multiplied by 1000. The uncertainty column of the Model Card `5|e` result table had the same fault and is corrected too.
- **The paper's own statement, note added:** `5|f|a|1`: the English original (Section V.C) says 'We saw in Table II' that G is correlated with S&P 500 membership, institutional ownership, trading volume and sales growth. These correlations are in Table V, and Table II is the distribution of G. The card now attributes the statement to the paper and notes that the correlations are in Table V (原文如此).
- **Left as it is:** standard errors, 7 cards (`2|c|a|3|c`, `3|d`, `3|e`, `4|c`, `5|b`, `5|c`, `5|d`). These are percentages (Table I), the mean and counts (Table II) and correlations (Tables III and V). None of these tables prints a standard error for them.
- **Left as it is:** stale number `3|f|a|3|c|a` ('假设 1990'): the text reads '原书假设 1990 年与 1999 年…相互独立' (the verb 'assumes' followed by a year), not a numbered assumption. The linked card `3|f|a|1|b` is the independence assumption, so the card is correct.
