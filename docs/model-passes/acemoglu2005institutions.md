# Post-Digest Model Passes Report: `acemoglu2005institutions`

- Owner: Xingtong Chen
- Generated: 2026-12-19 21:38 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 8 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-19)

- Backup: `D:\zt\backups\zt-before-econ10-organize-20261219b.sqlite3`.
- Source divisions: 摘要, §1 (1.1–1.3), §2 (2.1, 2.1.1–2.1.3), §3 (3.1, 3.2), §4 (4.1–4.6), §5 (5.1–5.4), §6 (6.1–6.7), §7 (7.1–7.4), §8 (8.1–8.3), §9 (9.1–9.4), §10, §11 参考文献, then figures 1–17 printed after the text.

### Final top line (680 Cards, 679 before; the extra Card is the new §8 summary)

| Address | Division | Cards |
|---|---|---|
| 1 | §1 导论 (with 摘要 `1\|a` and the structure Card `1\|b`) | 25 |
| 2 | §2 收入差异的根本原因 | 25 |
| 3 | §3 制度至关重要 | 29 |
| 4 | §4 命运的逆转 | 99 |
| 5 | §5 制度为何存在差异 | 30 |
| 6 | §6 无效率的来源 | 50 |
| 7 | §7 社会冲突观的实践 | 33 |
| 8 | §8 制度理论 | 14 |
| 9 | §9 理论的应用 | 60 |
| 10 | §10 未来研究方向 (with the bibliography note `10\|b`) | 6 |
| 11 | 术语表 | 121 |
| 12 | 参考文献 | 187 |

Models: `1|d|b` (concept, was `2|b`), `2|b` (concept, was `3|b`), `3|c` (concept, was `6|b`), `4|h|b` (empirical, 29 Cards, was `10|b`), `5|b` (concept, was `11|b`), `9|d|b` (concept, was `28|b`). No formal model.

### Crossers (old digest groups)

- 2: `2|a`–`2|a|2` to §1.1, the head and the rest to §1.2. 3: `3|a` to §1.3, the head became the §2 lead.
- 4 and 5: §2.1.2 and §2.1.3 under §2. 7: `7|a` to §3.2, the head became the §4 lead.
- 8: `8|a` to §4.2, head to §4.3. 9: §4.4. 10: `10|a` to §4.5, head to §4.6.
- 11: head became the §5 lead, with 12, 13 and 14 as §5.2–§5.4. 15: head became the §6 lead, with 16, 17 and 18 as §6.1–§6.3.
- 19: head to §6.4, `19|a|2` to §6.5. 20: head to §6.6, `20|a|2` to §6.7.
- 21: head became the §7 lead, with 22, 23 and 24 as §7.2–§7.4. 25: §8.1. 26: `26|a` to §8.2, head to §8.3.
- 27: head became the §9 lead. 28: `28|a` to §9.2, head to §9.3. 29: `29|a`–`29|a|1` to §9.4, head to §10.
- 30: `30|a` (bibliography note) to §10, head and figures 1–2 to the §3 opening.
- 31: figure 3 to §3.1, head and figures 4–9 to §4. 32 (figure 10): §4.2.
- 33: figure 11 to §4.2, figures 12–13 to §4.4, head and figures 14–17 to §4.6.
- Findings moved beside the notes or figure notes that report them.

### Leads

- Rewrite: the leads of §1–§7, §9 and §10, the heads of §1.2, §4.3, §4.6, §6.4, §6.6, §8.3 and §9.3, the four figure heads (`3|b`, `4|c`, `4|d|a`, `4|h|c`), the structure Card `1|b`, and the root index. Demote: `8`; the old head is now `8|a` (§8.1).

### Corrections

- `4|h|a`, `4|h|a|2|a`, `4|h|a|2|b`: the false remark that the figures were not supplied now points to the figure notes.
- `3|b|a`, `3|b|a|1`, `10|b`: wording about the digest's section file and page position replaced.
- Source lines of the findings for figures 3, 12 and 13 now link the figure notes.
- Position lines and in-text Links that named an old group head now go to the section meant (`1|e`, `2|d`, `4|d|a|a`, `4|f`, `5|d`, `5|e`, `5|f`, `6|b|a|3`, `6|d`, `7|c`, `7|d`, `7|e`, `7|e|a`, `8|a`).
- 30 location lines in 14 Cited Cards (§1.1, §6.5, §8.2, §9.4) now link the right section.
- Section heads retitled with the source's section numbers.

### Open point

- `4|b|2` follows the source text, which names figures 7 and 8 as "colonies and all other countries". The printed figures are in the other order: figure 7 shows non-colonies and figure 8 shows former colonies. The figure notes `4|c|a|3` and `4|c|a|4` follow the figures.

### Gates

- `term-link -Step relink` then `-PlanOnly`: cards_changed 0, cards_refused 0, complete true.
- `check.mjs`: 679 Cards before, 680 now, no other line. `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate (2026-12-19)

N/A: no formal models.

Charts outside a formal model, 2026-12-19: `1|d|b|a` and `2|b|a|3` are redrawn as svg with the chart kit. Backup: `D:\zt\backups\zt-before-plane-axes-20261219.sqlite3`.

## Claude's explanation cards (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ10-explain-20261219.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `/1|d|b` | concept | `/1|d|b|b` | 1 | 1 |
| `/2|b` | concept | `/2|b|b` | 0 | 2 |
| `/3|c` | concept | `/3|c|b` | 0 | 1 |
| `/4|h|b` | empirical | `/4|h|b|c` | 1 | 4 |
| `/5|b` | concept | `/5|b|b` | 0 | 2 |
| `/9|d|b` | concept | `/9|d|b|b` | 0 | 2 |

20 cards in all. Gate: `explain-model.mjs check` 0 faults; term-link plan: no change; `zt-check --tree` "no fault"; the formal models' other checks as before.

Optional parts without a card, with the reason:

- `/2|b|a`: a setting without equation or result; explained in the 直觉 card of the model
- `/3|c|a`: a setting without equation or result; explained in the 直觉 card of the model
- `/5|b|a`: a setting without equation or result; explained in the 直觉 card of the model
- `/9|d|b|a`: a setting without equation or result; explained in the 直觉 card of the model
- `/4|h|b|a|3|a`: first stage of the explained 2SLS; read in its estimate card (4|h|b|a|4|a)
- `/4|h|b|a|3|b`: reduced form; read in the 2SLS card as the numerator (4|h|b|a|3)
- `/4|h|b|a|3|c`: only adds geography controls to the explained 2SLS
- `/4|h|b|a|3|d`: only adds culture controls to the explained 2SLS
- `/4|h|b|a|3|e`: the reversal in the British subsample; read in its estimate card (4|h|b|a|5|d)
- `/4|h|b|a|3|f`: the reversal in the low-European subsample; its slope is read in 4|h|b|a|5|d

Statements of the digest's own cards found wrong or doubtful while writing, then checked against the paper on 2026-12-19 (backup `D:\zt\backups\zt-before-econ10-corrections-20261219.sqlite3`):

- **The paper's own statement, note added:** the relation is 极为紧密 at R² = 0.26. `/4|h|b|a|4|a` attributes the word to the paper and adds the correlation of about −0.51; its title no longer says 紧密.
