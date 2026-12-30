# Post-Digest Model Passes Report: `baker2006investor`

- Owner: Xingtong Chen
- Generated: 2026-12-30 08:05 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 19 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-30)

Backup: `D:\zt\backups\zt-before-econ23-organize-20261230.sqlite3` (taken by the main session). Scratch: `D:\zt-digest\_post\econ23\baker2006investor\`.

**Source divisions** (`book.zh.md`): 摘要 and an untitled introduction; I. 情绪对横截面的理论效应 (A. 情绪的横截面差异; B. 套利的横截面差异); II. 投资者情绪轶事史，1961—2002; III. 实证方法与数据 (A. 实证方法; B. 特征与收益 with 表 I; C. 投资者情绪 with 表 II and 图 1); IV. 实证检验 (A. 分组排序 with 表 III and 图 2; B. 多空投资组合的预测回归 with 表 IV and 表 V; C. 对早期数据的简要考察 with 表 VI; D. 系统性风险 with 表 VII; E. 盈利公告收益的预测回归 with 表 VIII); V. 结论; 参考文献. No appendix.

**Final top line** (Cards per branch):

| Top | Division | Cards |
| --- | --- | --- |
| 1 | 引言 (with 摘要; structure Card `1|e`) | 7 |
| 2 | I. 情绪对横截面的理论效应 (concept Model Card `2|a`; §I.A `2|b`, §I.B `2|c`) | 9 |
| 3 | II. 投资者情绪轶事史，1961—2002 (notes `3|b..3|b|3` with 7 Event Cards) | 12 |
| 4 | III. 实证方法与数据 (empirical Model Card `4|a`, 72 Cards; §III.A `4|b`, §III.B `4|c`, §III.C `4|d`) | 88 |
| 5 | IV. 实证检验 (§IV.A `5|a`, §IV.B `5|b`, §IV.C `5|c`, §IV.D `5|d`, §IV.E `5|e`) | 65 |
| 6 | V. 结论 | 1 |
| 7 | 术语表 | 94 |
| 8 | 参考文献 | 80 |

357 Cards before and after: no new Card, no demote.

**Crossers and how they were settled.** The five digest groups were cut across the source's sections, so the five group Cards were rewritten as the leads of 引言, §I, §II, §III and §IV in top-line order, and the content moved under them.
- Group 1 held 摘要, the introduction, §I and §II in one Direct chain: `1|c..1|c|4` (摘要, introduction) stay under old `1`, rewritten as 引言. Old `1|c|5..1|c|6` (§I.A) and `1|c|7` (§I.B) went under old `2` (now §I), with the concept Model Card old `1|d` (setting from the introduction and §I) as its first Side branch → `2|a`. Old `1|c|8..1|c|11` (§II, with its seven Event Cards) went under old `3` (now §II) → `3|b..3|b|3`.
- Group 2 held §III.A–C: old `2|a` (§III.A), `2|a|1..2|a|3` (§III.B), `2|a|4..2|a|7` (§III.C) and the empirical Model Card old `2|c` went under old `4` (now §III; model first → `4|a`).
- Groups 3, 4 and 5 held §IV.A, §IV.B–D, and §IV.E with §V: old `3|a..3|a|7` (§IV.A), `4|a..4|a|4` (§IV.B), `4|a|5..4|a|7` (§IV.C), `4|a|8..4|a|10` (§IV.D) and `5|a..5|a|4` (§IV.E) are the Side branches of old `5` (now §IV). The conclusion note old `5|a|5` moved onto the top line after §IV as the §V Card `6`, retitled `V. 结论：…`.
- All 32 Finding Cards moved beside the note that reports them (each names it in its `这一结果印证` line); the Event Cards already stood beside their notes.
- A call that could go the other way: the concept model `2|a` draws its setting partly from the introduction, but its mechanism is §I, so it is filed there.

**Leads written** (all `rewrite`): `1` 引言, `2` §I, `3` §II, `4` §III, `5` §IV; `6` (§V) only retitled; the root index and the structure Card `1|e` rewritten to the new top line. No subsection has subdivisions of its own.

**Corrections of text a move made false**: the `来源` lines of the 32 Finding Cards named the old group Card (`[[baker2006investor/N]] §…`); now `[[baker2006investor]] §…`.

**Source corrections**: none needed. Spot checks (表 III size row 2.37% / 0.92%, first principal components 49% and 53%, 80% negative EPS of the 1999–2000 IPOs) agree with the source.

**Gates**: `check.mjs`: top line only, no fault, no Card-count difference; `zt-check --tree baker2006investor`: no fault; `term-link -Step relink`: cards_changed 0, complete true, cards_refused 0; `-PlanOnly`: cards_changed 0, complete true, cards_refused 0.

**Cited Links (2026-12-30).** The 另见 Links of the Cited list now point at the Card that holds the cited passage (map: `D:/zt-digest/_post/econ23/cited/baker2006investor/map.json`; the line numbers are those of the bilingual source file that the Cited plan read, scholar file 8505, not `book.zh.md`). 232 place lines in 79 Cited Cards retargeted, 0 kept, 0 without a line number; Term Cards carry no such Links. `addlink.mjs plan`: 0 place lines without a 另见 Link. Gates: term-link relink then -PlanOnly cards_changed 0, complete true, cards_refused 0; zt-check --tree no fault.

## Post-digest Stage 2: illustrate (2026-12-30)

N/A — no formal models (every Model Card of this book is a concept or empirical model).

## Claude's explanation cards (2026-12-30)

Backup: `D:\zt\backups\zt-before-econ23-explain-20261230.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|a` | concept | `2\|a\|b` | 0 | 1 |
| `4\|a` | empirical | `4\|a\|d` | 1 | 7 |

11 cards in all. Gate: `explain-model.mjs check` 2 models, 11 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

## Final term-link convergence (2026-12-30)

After all three stages and the corrections, `zt-digest term-link -Step relink -CitationKey baker2006investor` then `-PlanOnly`: `ok  baker2006investor changed 10 added 27 repaired 0 refused 0 | plan 0 true` (plan: cards_changed, complete). `zt-check --tree`, settings, network, model and chart checks are the same as before the explanation pass.
