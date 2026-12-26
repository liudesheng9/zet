# Post-Digest Model Passes Report: `graham2001theory`

- Owner: Xingtong Chen
- Generated: 2026-12-25 11:29 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=6 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=20, same_true=0, synced_terms=0 / 48 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Escalations / Handoffs (`post_digest_handoff.json`)

- `{"key": "graham2001theory", "stage": "post-import", "head": "graham2001theory/2|c", "manual": [{"kind": "copy", "from": "graham2001theory/2|c|a|2", "target": "graham2001theory/1|d|a|1", "fix": "graham2001theory/2|c|a|2 corresponds to graham2001theory/1|d|a|1 of another model: if it restates it, import graham2001theory/1|d|a|1 and keep in graham2001theory/2|c|a|2 only what this model changes: a variant that rests on it (依赖 [[graham2001theory/1|d|a|1]]) and says how it differs (放宽 [[graham2001theory/1|d|a|1]] for a relaxed assumption, 特例 for a special case)"}]}`
- `{"key": "graham2001theory", "stage": "post-import", "head": "graham2001theory/2|c", "manual": [{"kind": "copy", "from": "graham2001theory/2|c|a|2", "target": "graham2001theory/1|d|a|1", "fix": "graham2001theory/2|c|a|2 corresponds to graham2001theory/1|d|a|1 of another model: if it restates it, import graham2001theory/1|d|a|1 and keep in graham2001theory/2|c|a|2 only what this model changes: a variant that rests on it (依赖 [[graham2001theory/1|d|a|1]]) and says how it differs (放宽 [[graham2001theory/1|d|a|1]] for a relaxed assumption, 特例 for a special case)"}]}`

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-organize-20261226.sqlite3` (made by the main session before the batch). Scratch: `D:\zt-digest\_post\econ40\graham2001theory\`.

**Source divisions** (`book.zh.md`): 摘要, 1. 引言; 2. 研究方法 (2.1–2.3); 3. 资本预算方法 (3.1, 3.2); 4. 资本成本 (4.1–4.3); 5. 资本结构 (5.1 with 5.1.1–5.1.2, 5.2 with 5.2.1–5.2.6, 5.3 with 5.3.1–5.3.2, 5.4–5.7, 5.8 with 5.8.1–5.8.4); 6. 结论; 附录.

**Final top line** (Cards per branch): 1 引言 (10) · 2 研究方法 (58) · 3 资本预算方法 (38) · 4 资本成本 (56) · 5 资本结构 (156) · 6 结论 (5) · 7 附录 (19) · 8 术语表 (122) · 9 参考文献 (80). 545 Cards (542 before, +3 from three demotes).

**Crossers and how they were settled.** The digest filed eight groups that crossed the source's sections. Group 1 (摘要–§2.2): the §1 chain stayed under top Card 1. The §2.1 and §2.2 chains moved under the old group-2 Card, which became the §2 lead over §2.3. Group 2 (§2.3–§4.1): the §3 notes became a new top Card (head = the §3.1 note, then demoted), and the §4.1 chain moved under the old group-3 Card, which became the §4 lead. Group 3 (§4.2–§5.1.1): its §5 intro and §5.1.1 chain moved into §5.1. The §5.1.2 group Card and its notes went under §5.1. The old group-7 Card (§5.5–§6) became the §5 lead. The old group-5 Card became the §5.2 lead, and the §5.2.2–§5.2.6 notes moved from group 6 under it. The old group-6 Card became the §5.3 lead. §5.4 (产品市场) moved from group 6 to §5, and the 5.4–5.8 notes are in source order under §5. The two 结论 notes became top Card 6 (§6). All Findings stand beside the note that reports them, for example the 表 1 sample shares beside 2|c and 2|c|1, the 表 6/7 factors beside the two 表 Cards of §5.1.2, the 表 8/9/10 issue factors beside those 表 Cards of §5.2.1, and the §4.2/§4.3 and §5.1.1 Findings beside their notes.

**Models after the move** (whole, unedited; each under the section where its span starts):

| Address | Kind | Level | Section |
|---|---|---|---|
| `2|a|a` | survey model (empirical) | 3 | §2.1 (s03:3) |
| `3|b|b` | capital-budgeting survey (empirical) | 3 | §3.2 (s05:13) |
| `3|b|2|b` | payback framework (concept) | 4 | §3.2 (s05:45) |
| `4|a|b` | cost of capital survey (empirical) | 3 | §4.1 (s06:1) |
| `5|a|a|c` | trade-off framework (concept) | 4 | §5.1.1 (s09:1) |
| `5|a|a|d` | capital-structure survey (empirical) | 4 | §5.1.1 (s09) |
| `5|b|b` | information asymmetry framework (concept) | 3 | §5.2 (s11) |
| `5|c|n|b` | agency framework (concept) | 4 | §5.3.1 (s13) |
| `5|d|a` | other mechanisms framework (concept) | 3 | §5.4 (s14:9) |

**Leads.** rewrite: 1 (引言), 2 (§2), 4 (§4), 5 (§5), 5|b (§5.2), 5|c (§5.3), the structure Card 1|h and the root index (edit_card without title). demote: 3 (§3; the §3.1 note is now 3|a), 5|a (§5.1; the §5 intro and §5.1.1 note is now 5|a|a with its chain and the two §5.1 models), 5|h (§5.8; the §5.8.1 note is now 5|h|a with its handwritten note and two Findings). Title of 6 set to "6. 结论（一）：…". 96 Findings whose source line linked a digest group Card now link the key.

**Source corrections.** None found in the Cards read.

**Gates.** `check.mjs`: top line as above, only "542 Cards before, 545 now" (the three demotes). `zt-check --tree graham2001theory`: no fault. Term relink: `cards_changed` 0, `complete` true, `cards_refused` 0; `-PlanOnly` the same.

**Cited Links (2026-12-26).** The `第 n 行` numbers count lines of the bilingual source (scholar file 5759, 1,356 lines). `map.json` has 41 entries (every heading down to 5.x.x). 217 place lines retargeted in 75 Cards. 6 lines kept, because their Link already named a Card inside the right section. In this book the retarget script (`retarget-C.mjs`) no longer keeps a Link that names the lead of the section: such Links (42 lines that named the old group Cards 5|b, 5|c, now the §5.2/§5.3 leads) were moved to the subsection Card. addlink found no place line without a Link, and no place line has "另见" in its own text. After the edits: term relink `cards_changed` 0, `complete` true, `cards_refused` 0 (PlanOnly the same). `zt-check --tree`: no fault.

## Claude's explanation cards (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-explain-20261226.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|a\|a` | empirical | `2\|a\|a\|c` | 1 | 3 |
| `3\|b\|2\|b` | concept | `3\|b\|2\|b\|b` | 0 | 1 |
| `3\|b\|b` | empirical | `3\|b\|b\|c` | 1 | 3 |
| `4\|a\|b` | empirical | `4\|a\|b\|c` | 1 | 4 |
| `5\|a\|a\|c` | concept | `5\|a\|a\|c\|b` | 0 | 1 |
| `5\|a\|a\|d` | empirical | `5\|a\|a\|d\|c` | 1 | 4 |
| `5\|b\|b` | concept | `5\|b\|b\|b` | 0 | 1 |
| `5\|c\|n\|b` | concept | `5\|c\|n\|b\|b` | 0 | 1 |
| `5\|d\|a` | concept | `5\|d\|a\|b` | 0 | 1 |

32 cards in all. Gate: `explain-model.mjs check` 9 models, 32 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Left as it is:** standard errors in 18 cards (`2|a|a|a|3|d`, `3|b|b|a|4|c`–`4|g`, `4|a|b|a|3|b`, `3|c`, `4|c`, `4|d`, `5|b`, `5|c`, `5|a|a|d|a|4|c`–`4|e`, `5|d`, `5|e`, `6|c`): the paper is a survey; Table 1 prints correlations with stars, and Tables 2 onward print response percentages and mean scores with stars for group differences. No table prints a standard error or a t statistic, so the cards are right.
