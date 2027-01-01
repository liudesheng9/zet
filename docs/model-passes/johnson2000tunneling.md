# Post-Digest Model Passes Report: `johnson2000tunneling`

- Owner: Xingtong Chen
- Generated: 2027-01-01 01:45 UTC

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

## Post-digest Stage 1: literature organize (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-organize-20270101.sqlite3`. Scratch: `D:\zt-digest\_post\econ25\johnson2000tunneling\`.

**Source divisions** (`book.zh.md`): 引言 (unnumbered, with the author footnote), I 法院如何容忍掏空, II 掏空案例, III 结论, then the reference list. No section has subsections.

**Final top line** (Cards per branch): 1 引言 (6) · 2 I 法院如何容忍掏空 (15) · 3 II 掏空案例 (6) · 4 III 结论 (5) · 5 术语表 (28) · 6 参考文献 (13). 72 Cards before, 74 after: two new heads (§I, §II), created at the tail and moved onto the top line after the 引言.

**Crossers.** Digest group 1 held 引言, §I and §II: its head stays as 引言 with the intro notes, the crisis event and the structure Card; the §I chain (`1|c|2..1|c|8`, now `2|a..2|a|6`) and the concept Model Card went under the new §I head; the §II case chain (`1|c|9..1|c|12`, now `3|a..3|a|3`, with the Marcilli event) under the new §II head. Digest group 2 is §III alone and stays as its head. The Direct chains of notes stay chains.

**Models after the move:** `2|b` concept (大陆法系与普通法系法院容忍合法掏空的比较法理框架, under §I where it starts). No Model Card edited.

**Leads.** rewrite: `1` (引言), `2` and `3` (new Cards, written as section leads), `4` (§III, retitled `III. 结论：…`), the structure Card `1|e` and the root index. No section has subdivisions, so no demote. No sentence made false by the moves (no Finding or note linked an old group Card in its `来源` line). No Card contradicted the source.

**Gates.** `check.mjs`: top line as above, "72 Cards before, 74 now", no fault. `zt-check --tree`: no fault. `term-link relink` then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2027-01-01).** Line numbers match the bilingual source of `cited/plan.json` (`files\5381`, 187 lines). Retargeted 26 `另见` Links in 12 Cards, kept 0, without a line number 0. No place line lacked a `另见` Link (addlink plan: 0 lines). Relink: `cards_changed` 0, `complete` true, `cards_refused` 0; `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate (2027-01-01)

N/A — no formal models. After Stage 1 the tree holds `2|b` concept; `zt-model-illustrate` runs on formal Model Cards only. `qa-box.mjs --key johnson2000tunneling` (through the batch render gate): 0 charts with a fault.

## Claude's explanation cards (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-explain-20270101.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|b` | concept | `2\|b\|b` | 0 | 1 |

2 cards in all. Gate: `explain-model.mjs check` 1 models, 2 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.
