# Post-Digest Model Passes Report: `laporta1999quality`

- Owner: Xingtong Chen
- Generated: 2026-12-25 11:29 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 20 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-organize-20261226.sqlite3` (made by the main session before the batch). Scratch: `D:\zt-digest\_post\econ40\laporta1999quality\`.

**Source divisions** (`book.zh.md`): 摘要 and 1. 引言与概述; 2. 制度发展理论 (2.1 政府绩效的衡量, 2.2 制度理论, 2.3 提出假说); 3. 数据 (no subsections; 表 1–3, 图 1–2); 4. 回归结果 (引子, 4.1 民族语言碎片化, 4.2 法律起源, 4.3 宗教信仰, 4.4 法律还是宗教？, 4.5 其他因素; 表 4–6 printed inside 4.1); 5. 结论; 附录 A; 附录 B.

**Final top line** (Cards per branch): 1 引言与概述 (10) · 2 制度发展理论 (18) · 3 数据 (86) · 4 回归结果 (51) · 5 结论 (4) · 6 附录 A (2) · 7 附录 B (2) · 8 术语表 (71) · 9 参考文献 (82). 327 Cards, unchanged.

**Crossers and how they were settled.** Group 1 held 摘要, §1 and §2 in one Direct chain: the abstract-and-§1 head (old 1|c) became top Card 1 with its §1 chain as a Side chain and the structure Card beside it; the old group Card became the §2 head (rewrite) with 2.1, 2.2, 2.3 as Side chains. Group 2 (§3) kept its head; its footnote 9 Card (§2 text carried across a page) moved to §2.3 beside the religion note (2|c|4|a), and the head's sentence about that footnote was dropped. Group 3 (§4) was split into its preamble and 4.1–4.5 Side chains. Group 4 held §5, 附录 A and 附录 B: the 附录 A and 附录 B Cards became top Cards 6 and 7. All 54 Findings stand beside the note that reports them (表 2/3 correlations under §3 notes, 表 4–6 coefficients under the 4.1–4.4 notes). Models (whole, unedited): `1|a|1|a` concept, three theories of institutions (level 4, filed under §1 where its source span starts, s01:31-41); `3|a|a` empirical cross-country OLS and horse race (level 3, filed under §3 where its span starts, s03:1; it runs through §4 and §5).

**Leads.** rewrite: 2 (§2), 4 (§4), 5 (§5, from the group summary), the structure Card 1|b, the root index. No demote. Clean titles: 1 → "1. 引言与概述：…", 6 → "附录 A：…", 7 → "附录 B：…". 3 (§3): one false sentence dropped, one link sentence corrected. 40 Findings whose source line linked a digest group Card now link the key.

**Source corrections.** None found in the Cards read.

**Gates.** `check.mjs`: top line as above, no fault, no Card-count change. `zt-check --tree laporta1999quality`: no fault. Term relink: `cards_changed` 0, `complete` true, `cards_refused` 0; `-PlanOnly` the same.

**Cited Links (2026-12-26).** The `第 n 行` numbers count lines of the bilingual source (scholar file 5399, 1,187 lines). `map.json` has 38 entries (sections, 表 1/3/4/5/6, footnotes 9–12). 75 place lines retargeted in 40 Cards (43 of them from the old §1+§2 group Card to §1), 0 kept, 0 without a line number. 207 place lines without any 另见 Link got one (addlink, 56 Cards: §2.1 → 2|a, §2.2 → 2|b, §2.3 → 2|c, §4.3–4.5). 6 more place lines whose text itself contains the word "另见" (Putnam lines 181/183 and the absolutism line 143/145, Cards 9|r, 9|ac, 9|ao) were skipped by the scripts and got ` 另见 [[laporta1999quality/2|b]]` by hand. After the edits: term relink `cards_changed` 0, `complete` true, `cards_refused` 0 (PlanOnly the same); `zt-check --tree`: no fault.

## Claude's explanation cards (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-explain-20261226.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `1\|a\|1\|a` | concept | `1\|a\|1\|a\|b` | 0 | 1 |
| `3\|a\|a` | empirical | `3\|a\|a\|e` | 1 | 6 |

10 cards in all. Gate: `explain-model.mjs check` 2 models, 10 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Left as it is:** scan2 ratio entry `3|a|a|a|7|d`: Table 6, property rights index, Catholic 0.0041 (0.0066) and 0.0062 (0.0044) with controls, both unstarred; the card already says 不显著 and the number under 标准误 is the printed standard error.
