# Post-Digest Model Passes Report: `graham2005economic`

- Owner: Xingtong Chen
- Generated: 2026-12-25 11:29 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=False |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 34 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-organize-20261226.sqlite3` (made by the main session before the batch). Scratch: `D:\zt-digest\_post\econ40\graham2005economic\`.

**Source divisions** (`book.zh.md`): 题记, 摘要, 1. 引言; 2. 研究方法 (2.1–2.4); 3. 报告盈余的重要性 (3.1, 3.2, 3.3 with 3.3.1–3.3.5, 3.4); 4. 为达到盈余基准而采取的行动 (4.1–4.5); 5. 平滑的盈余路径 (5.1, 5.2, 5.3); 6. 自愿性信息披露决策 (引子, 6.1 with 6.1.1–6.1.6, 6.2 with 6.2.1–6.2.5, 6.3); 7. 总结与结论; 附录 A.

**Final top line** (Cards per branch): 1 引言 (14) · 2 研究方法 (86) · 3 报告盈余的重要性 (28) · 4 为达到盈余基准而采取的行动 (19) · 5 平滑的盈余路径 (20) · 6 自愿性信息披露决策 (49) · 7 总结与结论 (9) · 8 附录 A (6) · 9 术语表 (131) · 10 参考文献 (117). 480 Cards (476 before, +4 from four demotes).

**Crossers and how they were settled.** Group 1 held 题记/摘要/§1 and §2: the §1 chain stayed under top Card 1; §2.1–2.4 were cut out as Side chains of the §2.1 head, which went to the top line and was demoted. Group 5 held §6–§6.2.2 and group 6 held §6.2.3–§6.3 plus §7: the 6.2.3–6.2.5 notes joined 6.2 as Side branches, the 6.3 chain joined §6, and the old group-6 Card became the §7 head over the §7 chain. Within §3 and §6 the digest's single Direct chains were cut into the source's sub-subsections (3.3.1–3.3.5, 6.1.1–6.1.6, 6.2.1–6.2.5). All 49 Findings stand beside the note that reports them (response rates beside 2|b|1, 表 3 benchmarks beside 3|j, 表 6/7 beside 4|a/4|j, 表 8–10 beside 5|a/5|j/5|k, 表 11–13 beside the 6.x notes); the 78% Finding (`1|c|1|a`) beside the abstract. Models (whole, unedited): `2|b|a` empirical survey model (level 3, §2.2 where its span starts, s03:23); `3|l|a` concept framework of market reactions (level 3, §3.4 where its span starts, s04:184).

**Leads.** rewrite: 1 (引言), 3 (§3), 4 (§4), 5 (§5), 6 (§6), 7 (§7, from the old group-6 summary), the structure Card 1|j and the root index. demote: 2 (§2; the §2.1 note is now 2|a with its limits Card), 3|k (§3.3; the 表 4 overview is now 3|k|a), 6|b (§6.1; the framework note is now 6|b|a), 6|c (§6.2; the 表 12 overview is now 6|c|a). 49 Findings whose source line linked a digest group Card now link the key. One "本组" sentence corrected (3|a|a).

**Source corrections.** None found in the Cards read.

**Gates.** `check.mjs`: top line as above, only "476 Cards before, 480 now" (the four demotes). `zt-check --tree graham2005economic`: no fault. Term relink: `cards_changed` 0, `complete` true, `cards_refused` 0; `-PlanOnly` the same.

**Cited Links (2026-12-26).** The `第 n 行` numbers count lines of the bilingual source (scholar file 5757, 1,665 lines). `map.json` has 46 entries (every heading down to 3.3.x and 6.x.x). 118 place lines retargeted in 46 Cards, 0 kept. The script left 3 lines alone (`noline` 3): one prose paragraph of Card 10|bz with no line number, kept as it is, and that Card's 第 993/995 行 lines, fixed by hand below. 204 place lines without any 另见 Link got one (addlink, 81 Cards). 2 more place lines (第 993/995 行, Card 10|bz) whose text itself contains "另见" got ` 另见 [[graham2005economic/5|j]]` by hand. After the edits: term relink `cards_changed` 0, `complete` true, `cards_refused` 0 (PlanOnly the same); `zt-check --tree`: no fault (run under the lock after repeated "changing read view").
