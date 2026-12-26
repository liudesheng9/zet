# Post-Digest Model Passes Report: `autor2015why`

- Owner: Xingtong Chen
- Generated: 2026-12-26 08:29 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 1 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-organize-20261226.sqlite3`. Work files: `D:\zt-digest\_post\econ40\autor2015why\` (`b1.mjs`, `b1.json`, `srcfix-0.json`, `leads.json`).

Source divisions (the paper has no section numbers): 引言 (no abstract), 自动化与就业如何相互作用, 美国劳动力市场的两极分化, 就业两极分化会导致工资两极分化吗？, 高技能职业增长的近期放缓, 波兰尼悖论：它会被克服吗？ (subsections 环境控制, 机器学习), 结论, 参考文献.

Final top line (204 Cards before, 208 now: four new section Cards, no demotes):

| Card | Division | Cards |
|---|---|---|
| `/1` | 引言, with the structure Card `/1\|p` | 6 |
| `/2` | 自动化与就业如何相互作用 (new Card) | 22 |
| `/3` | 美国劳动力市场的两极分化 (new Card) | 14 |
| `/4` | 就业两极分化会导致工资两极分化吗？ | 43 |
| `/5` | 高技能职业增长的近期放缓 (new Card) | 7 |
| `/6` | 波兰尼悖论：它会被克服吗？ (new Card; 环境控制 `/6\|c`, 机器学习 `/6\|d`) | 18 |
| `/7` | 结论 | 8 |
| `/8` | 术语表 | 26 |
| `/9` | 参考文献 | 63 |

Crossers (old group numbers):

- Group 1 held the introduction, the automation section and the polarization section. Its head became the 引言 Card. The two later chains went to two new section Cards, with the models `/2|b` and `/2|c` under the automation section.
- Group 2 held the wage section, the slowdown section and the opening and 环境控制 part of the Polanyi section. Its head became the wage section Card. The slowdown chain and the Polanyi chain went to two new section Cards. The model `/4|b` (measurement for the wage and slowdown sections) starts in the wage section and stays there.
- Group 3 held 机器学习 and the conclusion. The 机器学习 chain went under the Polanyi section as its second subsection. The head became the 结论 Card.
- Every Finding went beside the note that reports it (each note's 印证 line names it). Figure 1's note stays beside the polarization note that discusses it.

Call that could go the other way: the note `/4|a` also describes figure 3 (16 EU countries), which the source prints in the polarization section. It is one Card with the wage section's opening, so it stays there.

Models after the move: `/2|b` (concept, old `1|d`), `/2|c` (concept, old `1|e`), `/4|b` (empirical, old `2|b`), `/6|b` (concept, old `2|c`).

Leads, all by rewrite: `/1` to `/7` (four of them new Cards), the structure Card `/1|p`, and the root index. Only `/6` has subdivisions and a `小节索引`.

Corrections: the 来源 Links of 18 Findings named the old group Card; they now name the paper (`[[autor2015why]]`). No number or sign in a non-model Card was found to contradict the source.

Gates: `check.mjs` reports no fault, only "204 Cards before, 208 now". `zt-check --tree` says "no fault". `term-link` relink and plan: `complete` true, `cards_changed` 0, `cards_refused` 0. No broken Link names this key.

**Cited Links (2026-12-26).** The `第 n 行` numbers count lines of the bilingual source (scholar file 5287), not `book.zh.md`. `map.json` maps each heading and the footnotes with their own Cards (fn 5, 6, 7, 8, 9, 11). 114 place lines retargeted, 50 already right, 0 without a line number, in 46 Cards. Place lines without a `另见` Link: 0. Gates afterwards: relink and plan `complete` true, `cards_changed` 0, `cards_refused` 0; `zt-check --tree` "no fault".
