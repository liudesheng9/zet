# Post-Digest Model Passes Report: `chevalier2003word`

- Owner: Xingtong Chen
- Generated: 2026-12-25 11:29 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=False |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 10 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-organize-20261226.sqlite3`. Work folder `D:\zt-digest\_post\econ40\chevalier2003word\`.

**Source divisions** (`book.zh.md`): cover and 摘要, 1. 引言, 2. 数据, 3. 评论过程与评论的分布, 4. 模型设定, 5. 评论对销量的影响, 6. 评论变化对销量变化的影响, 7. 结论, then "7. 表格" (Tables 1–12 printed after the text), 8. 附录. No section has numbered subsections.

**Final top line** (Cards per branch): `1` 1. 引言 with the abstract (21, model `1|c`, structure Card `1|d`) · `2` 2. 数据 (16) · `3` 3. 评论的分布 (16) · `4` 4. 模型设定 (86, empirical model `4|b`) · `5` 5. 评论对销量的影响 (37) · `6` 6. 评论变化对销量变化的影响 (17) · `7` 7. 结论 (3) · `8` 8. 附录 (3) · `9` 术语表 (37) · `10` 参考文献 (19). 256 Cards before and after (no Card created).

**Crossers.** The digest gave the cover and abstract a top Card of their own (`1`): it became the first Side branch of the 引言 Card (`1|a`, retitled 摘要：…, its "本组" sentence corrected), and the structure Card went to `1|d`. Group 8 held §7 and all twelve tables with their findings. The tables are printed after §7 but discussed in §2–§6, so each table Card moved beside the note that discusses it, with its findings: Table 1 beside `2|a`, Table 2 beside `2|a|6`, Tables 3, 4, 5 beside `3|a`, `3|a|2`, `3|a|4`, Table 7 beside `4|a|8`, Table 6 beside `4|a|9`, Table 9 beside `5|a`, Tables 8 and 10 beside `5|a|4` (Table 8 is cited in §5, the subsample paragraph), Table 11 beside `5|a|5`, Table 12 beside `6|a|3`. §7 kept its two notes at `7`. Footnote 10 (§2, printed on a §3 page) moved beside `2|a|6`. All other findings moved beside the notes that report them. Five notes that said "表 N（见 [[…/8]]）" now link the table Card itself. Twelve table findings' source lines named the old group Card and now read `来源：[[chevalier2003word]] §7`.

**Leads.** All `rewrite`: the eight top Cards (§1 to §8), the root index and the structure Card `1|d`. No division has subdivisions, so no Card has a 小节索引.

**Source corrections.** None needed.

**Gates.** `check.mjs`: top line as above, no Card-count difference, no fault. `zt-check --tree chevalier2003word`: no fault. `term-link relink`, then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2026-12-26).** Line numbers match the bilingual source of `cited/plan.json` (scholar file 155). Map: cover, 摘要 and §1→`1`, §2→`2`, §3→`3`, §4→`4`, §5→`5`, §6→`6`, §7 and its tables→`7`, §8→`8`. 0 place lines retargeted (all 62 already right, since the section Cards kept their old group Cards), 0 without a line number, no Card edited. No place line lacked a `另见` Link. Relink and `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0. `zt-check --tree`: no fault.

**Digest charts redrawn with the kit (2026-12-26).** The hand-made digest chart of `chevalier2003word/1|c|a|1` (HTML-wrapped svg, flagged `svg-only` and other lint or geometry faults in `qa/bad.txt`) was rebuilt with the chart kit of zt-model-illustrate (module `D:\zt-digest\_post\econ40\redraw-R2\mods\chevalier2003word.mjs`, previewed with 0 faults in light and dark) and written under the econ40 write lock (tag `redraw-R2`). Only the ```chart fence changed in each Card. The two causal paths are now one kit graph with two group frames. Gates: `qa-box.mjs --key chevalier2003word`: 1 chart, 0 faults, every redrawn Card a kit chart with no lint. `term-link -Step relink` and `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0. `zt-check --tree chevalier2003word`: "no fault".
