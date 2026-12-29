# Post-Digest Model Passes Report: `reinhart2010growth`

- Owner: Xingtong Chen
- Generated: 2026-12-28 06:24 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=2, same_true=0, synced_terms=0 / 8 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-organize-20261228.sqlite3`.

**Source divisions.** An untitled 导论 (with footnotes 1–2), §I 2007—2009 年全球公共债务的累积, §II 债务、增长与通货膨胀 (A 来自发达国家的证据, B 来自新兴市场国家的证据), §III 私人部门债务：一个例证, §IV 结语, then REFERENCES. Figure 4 is printed after §IV and discussed in §III.

**Final top line (Cards per top Card).** `1` 导论 (48, with the models `1|e` (25) and `1|f` (16) and the structure Card `1|v`), `2` §I (5), `3` §II (24, with the model `3|a|a`), `4` §III (20, with the model `4|b`), `5` §IV 结语 (1), `6` 术语表 (15), `7` 参考文献 (5).

**Crossers.** Group `1` held 导论, §I and §II in one chain; group `2` held §III and §IV. The chain was cut at the section borders: `1|c|3` became the §I head, `1|c|4` the §II head (then demoted), and the §IV note `2|a|1` became its own top Card. The A and B chains became Side branches of §II. The 20 Findings of group 1 and the 2 of group 2 now stand beside the notes that report them (Figure 1, Figure 2, Table 1, the §II.B text, Figure 3, Figure 4). The models stay whole under the section where each starts: `1|e` and `1|f` in the 导论 (s01.md:15, s01.md:17), the debt-intolerance model under the §II mechanism note (`3|a|a`, s02.md:7), the private-debt model under §III (`4|b`).

**Leads.** `1` rewritten as the 导论 head (its old text was the group summary of 导论–§II). `3` demoted: a new §II summary lead, the old head kept as `3|a` (the §II mechanism note, with its model). `4` rewritten as the §III head (its old text was the group summary of §III–§IV). The root index and the structure Card `1|v` were rewritten to the new top line. No source correction was needed.

**Gates.** `check.mjs`: no fault, "118 Cards before, 119 now" (one demote). `zt-check --tree reinhart2010growth`: no fault. `term-link relink`: cards_changed 0; `-PlanOnly`: cards_changed 0, complete true, cards_refused 0.

**Cited Links (2026-12-28).** The place-line numbers count lines of the bilingual source (cache file 7279), so `map.json` uses its headings and its figure and table blocks (Figure 1 goes to §I, Table 1 to its Card under §II.A, Figure 4 to §III). Retargeted 17 lines in 4 Cited Cards, kept 0, added 0 (every place line had a Link), 0 without a line number. Relink and `zt-check` gates clean afterwards.

## Claude's explanation cards (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-explain-20261228.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `1\|e` | empirical | `1\|e\|c` | 1 | 4 |
| `1\|f` | empirical | `1\|f\|c` | 1 | 2 |
| `3\|a\|a` | concept | `3\|a\|a\|b` | 0 | 1 |
| `4\|b` | empirical | `4\|b\|c` | 1 | 2 |

16 cards in all. Gate: `explain-model.mjs check` 4 models, 16 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Left as it is:** `1|e|a|4|b`, `1|e|a|4|c`, `1|e|a|4|d`: Table 1 prints average and median real GDP growth by debt bracket (1.7, 1.9, United States −1.8 for 90 percent and above) with no standard error or test statistic, so "表中没有给出" is right.
