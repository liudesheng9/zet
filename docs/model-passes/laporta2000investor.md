# Post-Digest Model Passes Report: `laporta2000investor`

- Owner: Xingtong Chen
- Generated: 2026-12-22 02:32 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 0 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-21)

Backup: `D:\zt\backups\zt-before-econ20-organize-20261221.sqlite3`. Work files: `D:\zt-digest\_post\econ20\laporta2000investor\` (`c1.json`, `b1.ops`, `leads.json`, `edits.json`, `srcfix.json`).

Source divisions (`book.zh.md`): 摘要, 1. 引言, 2. 投资者保护, 3. 投资者保护的后果 (3.1 所有权与控制权模式, 3.2 金融市场, 3.3 实体经济后果), 4. 银行主导型与市场主导型治理, 5. 改革的可能性, 6. 结论. Table 1 is printed in §2. No appendix.

Final top line (208 Cards before, 211 now; the three new Cards are the leads of §2, §4 and §5):

| Card | Division | Cards |
|---|---|---|
| `/1` | 1. 引言, with 摘要 `/1\|c`, the concept model `/1\|d` and the structure Card `/1\|l` | 13 |
| `/2` | 2. 投资者保护, with the concept model `/2\|b` | 19 |
| `/3` | 3. 投资者保护的后果: 3.1 `/3\|a`, 3.2 `/3\|b`, 3.3 `/3\|c` | 13 |
| `/4` | 4. 银行主导型与市场主导型治理 | 7 |
| `/5` | 5. 改革的可能性, with the concept model `/5\|b` | 17 |
| `/6` | 6. 结论 | 1 |
| `/7` | 术语表 | 67 |
| `/8` | 参考文献 | 73 |

Crossers (old digest groups):

- Group 1 held 摘要, §1, §2 and §3.1. The 摘要 and §1 chain stayed under `/1`. The §2 chain, its model and its six Table 1 Findings (beside the Table 1 note `/2|a|2`) went under a new §2 Card. The §3.1 chain went to §3 as subsection 3.1.
- Group 2 held §3.2 to §6. Its head became the §3 lead. The §3.2 chain stayed. The §3.3 part of the chain became subsection 3.3. The §4 and §5 chains went under new §4 and §5 Cards, the reform model with §5. The §6 note went to the top line as §6.
- The §3 preamble is in the first note of 3.1 (`/3|a`, source line "§3 与 §3.1"). It stays there and the §3 lead now carries the preamble's claim.

Models after the move: `/1|d` (concept, level 1; old `1|d`), `/2|b` (concept, level 1; old `1|e`), `/5|b` (concept, level 1; old `2|b`).

Leads: rewrite `/1` (§1), `/3` (§3, with 小节索引), the structure Card `/1|l`, and the root index. New summary Cards `/2` (§2), `/4` (§4) and `/5` (§5). Titles with the source label: `/3|a`, `/3|b`, `/3|c`, `/6`. The source lines of the six §2 Findings linked the old group Card `/1`. They now link the Literature Card, `来源：[[laporta2000investor]] §2`.

Source corrections: none. No number in a non-model Card contradicts the source.

Gates: `check.mjs` prints only "208 Cards before, 211 now". `zt-check --tree laporta2000investor`: "no fault". `term-link -Step relink`: 3 Cards changed, 26 Links added. The `-PlanOnly` run gives `complete` true, `cards_changed` 0, `cards_refused` 0. No broken Link names this key.

**Cited Links (2026-12-21).** The 另见 Links of the Cited list now point at the Card that holds the cited passage (map: `D:/zt-digest/_post/econ20/cited/laporta2000investor/map.json`; the line numbers are those of the bilingual source file that the Cited plan read). 194 place lines in 72 Cited Cards retargeted, 0 kept, 0 without a line number; Term Cards carry no such Links. Gates: term-link relink then -PlanOnly cards_changed 0, complete true, cards_refused 0; zt-check --tree no fault.

## Post-digest Stage 2: illustrate (2026-12-21)

N/A: the book has no formal Model Card (its models are concept or empirical models), so Stage 2 does not apply.

## Claude's explanation cards (2026-12-21)

Backup: `D:\zt\backups\zt-before-econ20-explain-20261221.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `1\|d` | concept | `1\|d\|b` | 0 | 1 |
| `2\|b` | concept | `2\|b\|b` | 0 | 1 |
| `5\|b` | concept | `5\|b\|b` | 0 | 1 |

6 cards in all. Gate: `explain-model.mjs check` 3 models, 6 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.
