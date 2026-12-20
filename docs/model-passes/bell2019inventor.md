# Post-Digest Model Passes Report: `bell2019inventor`

- Owner: Xingtong Chen
- Generated: 2026-11-29 15:22 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `clean` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 7 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-11-29)

Live box `D:\zt`. Every write ran under the shared batch lock (`zt-write-lock.mjs`). Scripts were run from `E:\zet\skills\zt-literature-organize\scripts`. No DeepSeek calls.

Backup: the batch-wide Stage 1 backup `D:\zt\backups\zt-before-iof17-organize-2026-11-29.sqlite3` (no separate backup for this paper).

Prerequisites: `run-report.json` `completeness.complete: true`. Tree not locked. `get_terms bell2019inventor` showed `coverage.missing: 0` (28 rows, 28 published) and 0 faults.

### Source divisions

The digested source (`book.zh.md`) and the English headings of the bilingual source (scholar:1035) have these divisions: front matter (NBER cover, acknowledgements); 摘要; I 引言; II 数据 (II.A 数据来源, II.B 样本界定, II.C 变量定义与描述性统计); III 发明人的出生时特征 (III.A, III.B); IV 童年环境与接触创新 (IV.A 父母, IV.B 父母的同事, IV.C 邻里, IV.D 邻里效应对创新水平的影响); V 发明人的职业生涯; VI 结论; 参考文献; 在线附录 (匹配算法, then the main-text Tables I–VI, Appendix Tables I–III and Figures I–XI without a heading of their own, then 在线附录图 I–V). Both files print III.B and IV.A–IV.D at `#` level. Their numbering makes them subsections of III and IV, so they were nested.

### Final tree (top line)

```
1  封面元数据与致谢声明 (old 1)            1|c cover data · 1|d structure Card
2  摘要 (old 2)
3  I 引言 (old 3)
4  II 数据 (old 4, rewrite)                4|a II.A (+ footnote, event, findings 4|a|b–c) · 4|b II.B · 4|c II.C · 4|d empirical model (97 Cards)
5  III 发明人的出生时特征 (new, demote)    5|a III.A (old 5 + findings) · 5|b III.B (old 6)
6  IV 童年环境与接触创新 (new, demote)     6|a §IV preamble (old 7|a) · 6|b IV.A (old 7) · 6|c IV.B (old 8) · 6|d IV.C (old 9) · 6|e IV.D (old 10)
7  V 发明人的职业生涯 (old 11)             incl. concept model 7|b
8  VI 结论 (old 12)
9  在线附录 (old 13, rewrite)              9|a 匹配算法 (+ finding 9|a|a) · 9|b 正文表格与图 (old 13|a|2..21) · 9|c 附录图 I (old 14) · 9|d 附录图 II–III (old 15) · 9|e 附录图 IV–V (old 16)
10 术语表 (Term list)                      29 Cards
11 参考文献 (Cited list)                   56 Cards
```

Batches (from tail to head, `batch.mjs --commit`; every preview was `complete true, refusals [], breaks 0`):
1. `01-appendix.ops`: moved old 14, 15 and 16 under old 13. Split the exhibits chain 13|a|2..13|a|21 off the matching-algorithm chain. Moved finding 13|b under 13|a. Reordered (118 Cards renamed).
2. `02-sec4.ops`: moved old 8, 9 and 10 under old 7. Split the IV.A chain 7|a|1..7|a|6 off the §IV preamble 7|a. Reordered (187 renamed).
3. `03-sec3.ops`: moved old 6 (III.B) under old 5 (203 renamed).
4. `04-sec2.ops`: split the single II chain into II.A (4|a..4|a|3), II.B (4|a|4..4|a|7) and II.C (4|a|8..4|a|11) as Side branches of 4. Moved findings 4|c and 4|d under II.A. Reordered (111 renamed).

### Crossers and how each was settled

- Old 4 (II) held II.A, II.B and II.C on one Direct chain, so the subdivisions were not nested. The chain was split into three Side branches of 4, with the model 4|d last. The model spans §II–V and the appendix, and it stays whole at II, where it starts.
- Old 4|c and 4|d (§II.A findings) were filed at II level. They were moved under II.A.
- Old 5 (III.A) and old 6 (III.B) were two top Cards of one division. A new III summary was made by demote. Old 5 became III.A (`5|a`, retitled; its line `§III - 发明人的出生时特征` was dropped), and old 6 became III.B (`5|b`, retitled without `第 6 组`).
- Old 7 was a crosser between §IV and §IV.A: its head spoke for both, and its first chain Card 7|a was the §IV preamble. A new IV summary was made by demote. The preamble stands first (`6|a`). Old 7 became IV.A (`6|b`). Its first sentence and source line were corrected to IV.A, and its 小节索引 lines were dropped. Old 8, 9 and 10 became IV.B, IV.C and IV.D.
- Old 13 (online appendix) shared one Direct chain between the matching algorithm and the main-text exhibits. The exhibits were split off as their own branch `9|b`. Old 14–16 (online appendix figures) were top Cards and were moved into the appendix.

### Summary leads, titles, index

- `leads.mjs --commit`: `rewrite 4` (II), `demote 5` (new III summary), `demote 6` (new IV summary), `rewrite 9` (在线附录).
- Hand edits, in one locked `zt-digest call`: the IV.A text (`6|b`), titles of `5|b` and `9|d` (the digest `第 N 组` prefixes were removed), and the root index (now one line per top Card in source order).
- Card count: 345 before, 347 after (the two new summary leads). No whole unit changed size.

### Gate

- `node scripts/check.mjs bell2019inventor <snapshot>`: top line as above, Term list then Cited list at the tail. The only report is the expected `345 Cards before, 347 now` (the two new leads).
- `zt-check --tree bell2019inventor`: `no fault` (exit 0).
- `list_broken_links` (agent): empty.
- Term relink `zt-digest term-link -Step relink -CitationKey bell2019inventor`: `cards_changed 0, links_added 0, links_repaired 0, cards_refused 0, complete true`. `-PlanOnly`: `cards_changed 0, complete true, cards_refused 0`.

### Judgement calls

- The online appendix figures stay in the digest's groupings (II–III together in `9|d`, IV–V together in `9|e`). They are not split into one branch per figure. Each group Card already summarizes its figures.
- The unheaded main-text exhibits (Tables I–VI, Appendix Tables I–III, Figures I–XI) were given their own appendix branch `9|b`, separate from 匹配算法 `9|a`. The source puts them after the matching-algorithm heading without a heading of their own.

## Post-digest Stage 2: illustrate (2026-11-29)

N/A — no formal models. The tree holds two Model Cards: `bell2019inventor/4|d` (level `empirical`) and `bell2019inventor/7|b` (level `concept`). No illustrate backup was taken.

## Final term-link -PlanOnly (2026-11-29)

`{"ok":true,"complete":true,"cards_changed":0,"links_added":0,"links_repaired":0,"cards_refused":0}`

## Claude's explanation cards (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ-all-explain-20261219.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `4\|d` | empirical | `4\|d\|d` | 3 | 6 |
| `7\|b` | concept | `7\|b\|b` | 0 | 1 |

12 cards in all. Gate: `explain-model.mjs check` 2 models, 12 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **The paper's own statement, note added:** `4|d|a|6|b`: the paper says 75%. Its inputs give 80% (1.6/2) or about 78% (1.594/2.044).
