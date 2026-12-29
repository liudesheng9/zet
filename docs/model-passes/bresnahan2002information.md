# Post-Digest Model Passes Report: `bresnahan2002information`

- Owner: Xingtong Chen
- Generated: 2026-12-28 21:55 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 16 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-organize-20261228.sqlite3`.

**Source divisions.** Abstract; I. 引言; II. 分析框架 (A–D); III. 数据描述 (A–D); IV. 实证方法 (A 替代解释); V. 实证结果 (A–E); VI. 结论; 附录：数据详情 (A Computer Intelligence Infocorp 变量, B 基于 Compustat 的变量, C 调查特征); 参考文献. The source has one appendix with three lettered parts, so it stays one top Card with A, B and C as its subdivisions.

**Final top line (Cards per top Card).** `1` I. 引言 (8, with the structure Card `1|f`), `2` II. 分析框架 (17, with the model `2|f`), `3` III. 数据描述 (13), `4` IV. 实证方法 (91, with the empirical model `4|c` of 82 Cards), `5` V. 实证结果 (26), `6` VI. 结论 (2), `7` 附录：数据详情 (5), `8` 术语表 (57), `9` 参考文献 (65).

**Crossers.** Group 1 held the abstract and §I–§III; group 2 held §IV–§VI; group 3 the appendix. The chains were cut at the subsection borders, each subsection chain became a Side branch of its section, and the heads of §II, §III, §V and §VI became top Cards. The appendix chain was split into A, B and C. The 9 Findings now stand beside the notes that cite them (`印证` lines). The framework model `2|f` is filed under §II (s02.md:1). The empirical model `4|c` has no source line; its first parts are the data (§III) and the estimating design (§IV), and it was filed under §IV, where the estimating equations start. That call could go the other way (§III).

**Leads.** `1` rewritten as the §I head, `4` as the §IV summary lead and `7` as the appendix summary lead (all three were group summaries). `2`, `3` and `5` demoted: new summary leads for §II, §III and §V, with the old heads kept as `2|a` (§II opening), `3|a` (§III opening, with footnote 10 and the response-rate Finding) and `5|a` (§V.A). The root index and the structure Card `1|f` were rewritten to the new top line. No source correction was needed.

**Gates.** `check.mjs`: no fault, "282 Cards before, 285 now" (three demotes). `zt-check --tree bresnahan2002information`: no fault. `term-link relink`: cards_changed 2, links_added 0; `-PlanOnly`: cards_changed 0, complete true, cards_refused 0.

**Cited Links (2026-12-28).** The place-line numbers count lines of the bilingual source (cache file 5707), so `map.json` uses its headings. Retargeted 46 lines in 18 Cited Cards, kept 0. Added 136 Links to place lines that had none (47 Cards). 0 without a line number. Relink and `zt-check` gates clean afterwards.

## Claude's explanation cards (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-explain-20261228.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|f` | concept | `2\|f\|b` | 1 | 2 |
| `4\|c` | empirical | `4\|c\|e` | 2 | 6 |

13 cards in all. Gate: `explain-model.mjs check` 2 models, 13 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Left as it is:** standard errors in `4|c|a|10|c`–`4|c|a|10|h` and `4|c|a|14|b`–`4|c|a|14|d` (notgiven list). Tables IV, V and IX print Spearman partial correlations and means with significance stars only, with no standard errors and no t statistics.
- **Left as it is:** the ratio entries `4|c|a|11|b`–`4|c|a|13|g`. Each number labelled 标准误 is a clustered standard error from Tables VI–VIII. Each claim of significance follows the table's own stars. The one entry below 1 (`4|c|a|11|e`, .0116 with .0641) is correctly called 不显著. The cards `4|c|a|12|c` and `4|c|a|13|d` already note the stars that look generous.
