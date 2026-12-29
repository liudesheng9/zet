# Post-Digest Model Passes Report: `brynjolfsson2023generative`

- Owner: Xingtong Chen
- Generated: 2026-12-28 06:24 UTC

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

## Post-digest Stage 1: literature organize (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-organize-20261228.sqlite3`.

**Source divisions.** Front matter (NBER cover); 摘要 with the unnumbered introduction; 1 生成式 AI 与大语言模型 (1.1, 1.2); 2 研究场景 (2.1–2.3); 3 部署、数据与实证策略 (3.1–3.3); 4 主要结果 (4.1, 4.2 with 4.2.1–4.2.3); 5 遵循度、学习与对话变化 (5.1, 5.2, 5.3 with 5.3.1–5.3.2); 6 对工作体验的影响 (6.1–6.3); 7 结论; 参考文献. The source has no appendix in the digested text (the appendix figures are cited inside the sections).

**Final top line (Cards per top Card).** `1` 封面与出版信息 (3, with the structure Card `1|d`), `2` 摘要与引言 (23), `3` 1 生成式 AI 与大语言模型 (24), `4` 2 研究场景 (20), `5` 3 部署、数据与实证策略 (114), `6` 4 主要结果 (36), `7` 5 遵循度、学习与对话变化 (89), `8` 6 对工作体验的影响 (35), `9` 7 结论 (5), `10` 术语表 (40), `11` 参考文献 (74). 463 Cards, count unchanged.

**Crossers.** The digest filed 17 group tops, several of them on a subsection (1.2, 2.2–2.3, 3.3, 4.2, 5.1, 5.2, 5.3) or across a section border (group 11 held §4.2.3 and the §5 introduction, group 15 held §5.3.2 and §6–§6.1, group 16 held §6.2–§6.3). The subsection groups became Side branches of their section Card (`3|c`, `4|b`, `5|c`, `6|j`, `7|b`, `7|c`, `7|d`, `8|c`). The §4.2.3 chain moved under §4.2 (`6|j|d`), the §5.3.2 chain under §5.3 (`7|d|c`), and the §6 introduction and §6.1 chain under §6 (`8|a`, `8|b`). The §2.3 and §3.2 chains were cut from the §2.2 and §3.1 chains into their own branches (`4|c`, `5|b`). Every Finding now stands beside the note that cites it (`印证` lines).

**Models (whole, under the section where each starts).** `3|b|a` (5 Cards, §1.1), `3|c|b` (5, §1.2), `4|b|a|a` (5, §2.2), `5|c|b` (101, §3.3: the staggered difference-in-differences model, which §4–§6 also use), `7|c|b` (33, §5.2), `7|d|a|a` (26, §5.3), `8|d|a` (16, §6.3).

**Leads.** Top Cards `2`–`8` rewritten as summary leads of the source divisions (each was a group summary), `9` retitled. The sub-summaries `4|b`, `6|j` and `8|c` lost their "本组/第 N 组" wording and got §-titles. The root index and the structure Card `1|d` were rewritten to the new top line. No source correction was needed.

**Gates.** `check.mjs`: no fault, Card count unchanged. `zt-check --tree brynjolfsson2023generative`: no fault. `term-link relink`: cards_changed 9, links_added 2 (applied); `-PlanOnly`: cards_changed 0, complete true, cards_refused 0.

**Cited Links (2026-12-28).** The place-line numbers count lines of the bilingual source (cache file 145), so `map.json` uses its headings. Retargeted 72 lines in 25 Cited Cards, kept 72 (already on a finer Card of the right section), 79 already right. 0 Links added (every place line had one), 0 without a line number. One entry (`11|bl`, a dash-continued author line) has no place line. Relink and `zt-check` gates clean afterwards.

## Claude's explanation cards (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-explain-20261228.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `3\|b\|a` | concept | `3\|b\|a\|b` | 0 | 1 |
| `3\|c\|b` | concept | `3\|c\|b\|b` | 0 | 1 |
| `4\|b\|a\|a` | concept | `4\|b\|a\|a\|b` | 0 | 1 |
| `5\|c\|b` | empirical | `5\|c\|b\|e` | 1 | 7 |
| `7\|c\|b` | empirical | `7\|c\|b\|d` | 1 | 5 |
| `7\|d\|a\|a` | empirical | `7\|d\|a\|a\|d` | 1 | 3 |
| `8\|d\|a` | empirical | `8\|d\|a\|d` | 1 | 2 |

31 cards in all. Gate: `explain-model.mjs check` 7 models, 31 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `5|c|b|a|3|a`: adds or drops a fixed effect of the base spec (1); read in the 解读 of [[5|c|b|a|3]] and the main estimate card
- `5|c|b|a|3|b`: adds or drops a fixed effect of the base spec (1); read in the 解读 of [[5|c|b|a|3]] and the main estimate card
- `5|c|b|a|3|c`: adds or drops a fixed effect of the base spec (1); read in the 解读 of [[5|c|b|a|3]] and the main estimate card
- `5|c|b|a|3|d`: adds or drops a fixed effect of the base spec (1); read in the 解读 of [[5|c|b|a|3]] and the main estimate card
- `5|c|b|a|3|e`: adds or drops a fixed effect of the base spec (1); read in the 解读 of [[5|c|b|a|3]] and the main estimate card
- `5|c|b|a|3|f`: same equation (1) with another outcome; its estimate is read in the main RPH, sentiment or chapter cards
- `5|c|b|a|3|g`: same equation (1) with another outcome; its estimate is read in the main RPH, sentiment or chapter cards
- `5|c|b|a|3|h`: same equation (1) with another outcome; its estimate is read in the main RPH, sentiment or chapter cards
- `5|c|b|a|3|i`: same equation (1) with another outcome; its estimate is read in the main RPH, sentiment or chapter cards
- `5|c|b|a|3|j`: same equation (1) with another outcome; its estimate is read in the main RPH, sentiment or chapter cards
- `5|c|b|a|3|k`: same equation (1) with another outcome; its estimate is read in the main RPH, sentiment or chapter cards
- `5|c|b|a|3|l`: same equation (1) with another outcome; its estimate is read in the main RPH, sentiment or chapter cards
- `5|c|b|a|3|m`: same equation (1) with another outcome; its estimate is read in the main RPH, sentiment or chapter cards
- `5|c|b|a|3|n`: same equation (1) with another outcome; its estimate is read in the main RPH, sentiment or chapter cards
- `5|c|b|a|3|o`: same equation (1) with another outcome; its estimate is read in the main RPH, sentiment or chapter cards
- `5|c|b|a|3|p`: dynamic form of (1) used for pre-trend checks; read in the parallel-trends card (假设 1)
- `5|c|b|a|3|p|a`: event study of escalation share, same design; read in the customer-sentiment card
- `5|c|b|a|3|q`: family of robust staggered estimators; read in the 解读 of the robustness check 5|c|b|a|6|j
- `5|c|b|a|3|r`: descriptive conditional means (experience curves), no new source of variation
- `5|c|b|a|3|d|a`: interaction of (1) with initial adherence; read in the adherence estimate card 5|c|b|a|8|a
- `5|c|b|a|3|d|a|a`: descriptive adherence means and residuals; read in the adherence estimate card
- `5|c|b|a|3|e|a`: interaction of (1) with skill quintiles; read in the Q1 estimate card 5|c|b|a|7|a
- `5|c|b|a|3|e|b`: interaction of (1) with tenure groups; same reading as the skill interaction
- `7|c|b|a|3|a`: same event-study equation on outage chats; read in the outage estimate card 7|c|b|a|5|b
- `7|c|b|a|3|a|a`: subsample of the outage spec; read in the high-adherence estimate card
- `7|c|b|a|3|a|b`: subsample of the outage spec; read in the high-adherence estimate card
- `7|c|b|a|3|b`: descriptive hourly share; read in the outage verification card
- `7|d|a|a|a|3|a`: applies the cosine similarity of the base spec within agent; read in its 解读
- `7|d|a|a|a|3|b`: group comparison of the base measure; read in the low-skill estimate card
- `7|d|a|a|a|3|c`: applies the cosine similarity across skill groups; read in the convergence estimate card
- `8|d|a|a|2|a`: same attrition equation with skill instead of tenure groups; read in the attrition spec card
- `3|b|a|a`: concept 设定 with no display equation; it carries 直觉 lines and is read in the model 直觉 card
- `3|c|b|a`: concept 设定 with no display equation; it carries 直觉 lines and is read in the model 直觉 card
- `4|b|a|a|a`: concept 设定 with no display equation; it carries 直觉 lines and is read in the model 直觉 card

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Left as it is:** `5|c|b|a|5|l` (NPS −0.128, SE 0.660) and `5|c|b|a|5|p` (Log(NPS) −0.000406, SE 0.00915): the numbers in parentheses in Table 3 are standard errors, the estimates carry no stars, and both cards say "不显著", which is right. The other 19 scan2 ratio entries have |value/se| above 1.7 and match the stars.
