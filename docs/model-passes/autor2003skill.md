# Post-Digest Model Passes Report: `autor2003skill`

- Owner: Xingtong Chen
- Generated: 2026-12-19 22:07 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=1 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 14 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-19)

- Backup: `D:\zt\backups\zt-before-econ10-organize-20261219b.sqlite3`.
- Source divisions: 摘要 and 引言, §I (I.A, I.B), §II (II.A, II.B), §III (III.A, III.B), §IV (IV.A–IV.C), §V (V.A, V.B), §VI, §VII, 数据附录 (A.1–A.8), 附录 1, 附录 2, 参考文献.

### Final top line (398 Cards, 397 before; the extra Card is the new §III summary)

| Address | Division | Cards |
|---|---|---|
| 1 | 引言 (with 摘要 and the structure Card `1\|d`) | 10 |
| 2 | §I (2\|b I.A, 2\|c I.B) | 49 |
| 3 | §II (3\|c II.A, 3\|d II.B) | 70 |
| 4 | §III (4\|a III.A, 4\|b III.B) | 15 |
| 5 | §IV (5\|b IV.A, 5\|c IV.B, 5\|d IV.C) | 16 |
| 6 | §V (6\|b V.A, 6\|c V.B) | 15 |
| 7 | §VI (7\|a text, 7\|b model, 7\|c Table VII notes) | 42 |
| 8 | §VII | 1 |
| 9 | 数据附录 (9\|a–9\|h = A.1–A.8) | 15 |
| 10 | 附录 1 | 1 |
| 11 | 附录 2 | 18 |
| 12 | 术语表 | 63 |
| 13 | 参考文献 | 82 |

Models: `2|b|b` (formal, 28 Cards, was `3|b`), `3|b` (empirical, 57 Cards, was `4|b`), `7|b` (formal, 16 Cards, was `10|b`).

### Crossers (old digest groups)

- 3: head to I.A, `3|a|4`–`3|a|6` to I.B. 5: head to II.A, `5|a|2`–`5|a|3` to II.B.
- 6 and 7: III.A and III.B under a new §III summary.
- 11: `11|a` became the §VII top Card, the head went to 数据附录.
- 12: head to A.6, `12|a|3` to A.7. 13: head to A.8, `13|a|2` to the Table VII notes.
- 14: head to 附录 2, `14|a`–`14|a|2` to the Table VII notes, `14|a|3` to 附录 1.
- Footnotes 12, 24 and 29 moved to the notes where their markers stand. Findings moved beside the notes that report them.

### Leads

- Rewrite: 1, 1|d (structure Card), 2, 2|b, 3, 3|c, 5, 6, 7, 9, 9|f, 9|h, 11, and the root index. Demote: 4.

### Corrections

- Source lines of footnotes 12, 24 and 29, and of `3|d|1|a`.
- `4|b|a|3`: the false remark that footnote 17 was not supplied now points to `5|a`.
- `4|a`, `4|b`: position lines and digest-group wording. `13|e`: its E 面板 Link now goes to `7|c|3`.
- 22 section heads and notes retitled with the source's section labels.

### Gates

- `term-link -Step relink` then `-PlanOnly`: cards_changed 0, cards_refused 0, complete true.
- `check.mjs`: 397 Cards before, 398 now, no other line. `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ10-illustrate-20261219.sqlite3`.

| Head | Module (`~/.claude/skills/zt-model-illustrate/modules/`) | Figures | 直觉 |
| --- | --- | --- | --- |
| `2\|b\|b` | `autor2003skill-2_b_b.mjs` | 10 (Model Card in 4 parts, 9 setting Cards) | 2 new (`a\|g`, `a\|h\|a`), 7 kept |
| `7\|b` | `autor2003skill-7_b.mjs` | 4 (Model Card in 4 parts, 3 setting Cards) | 1 new (`a\|c`), 2 kept |

### Parameters of the curves

- `2|b|b`: illustrative, not from the paper. β = 0.5, endowments (r, n) = (1 − s, s) with s uniform on (0, 1). Then θ = 1/(4ρ²), w_N = 1/(4ρ), η* = 4ρ², and C = 0 at ρ = 0.5. The base price is ρ = 0.4. The captions say so.
- `7|b`: σ = 1.4 (range 0 to 2) and 3.9 and 3.3 log points a year are the paper's. The 1998 point (relative employment +0.92, relative wage +0.12, 1970 = 0) is derived from them over 28 years, and the caption says that the paper does not report it.

### Gates

- `zt-check --charts`: 10 and 4 charts, 0 lint faults, 0 Cards without a figure, 0 without a full 直觉.
- `verify.mjs`: 0 lint faults, 0 render failures, light and dark. `qa-box.mjs`: 0 faults in the 15 charts of the book.
- `check-settings`, `check-model --stage final`, `check-network`: clean. `zt-check --skip-shared`: 0 faults. `check-premises`: `7|b` none; `2|b|b` 5 pointer hits, the same number as before the write.
- `term-link -Step relink` (1 Card, 1 Link added), then `-PlanOnly`: cards_changed 0, cards_refused 0, complete true.

Charts outside a formal model, 2026-12-19: `3|b|a|4|a` (figure I, from table II panel A) is redrawn on formal axes. Backup: `D:\zt\backups\zt-before-plane-axes-20261219.sqlite3`.

## Claude's explanation cards (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ10-explain-20261219.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `/2|b|b` | formal | `/2|b|b|c` | 9 | 1 |
| `/3|b` | empirical | `/3|b|e` | 5 | 8 |
| `/7|b` | formal | `/7|b|c` | 3 | 2 |

31 cards in all. Gate: `explain-model.mjs check` 0 faults; term-link plan: no change; `zt-check --tree` "no fault"; the formal models' other checks as before.

Optional parts without a card, with the reason:

- `/2|b|b|a|b`: read inline in the 解读 card of 2|b|b|a (the plus sign)
- `/2|b|b|a|c`: read inline in the 解读 card of 2|b|b|a (the outer exponents)
- `/2|b|b|a|d`: follows from production function (1); worked number in the 解读 card of 2|b|b|a
- `/2|b|b|a|e`: step 1 of the solution order in the 解读 card of 2|b|b|a|g
- `/3|b|a|3|a`: explained with its estimate, the 解读 card of 3|b|a|5|a
- `/3|b|a|3|b`: same equation as 3|b|a|3 in other decades; read in the 解读 cards of 3|b|a|2|a and 3|b|a|6|a
- `/3|b|a|3|c`: same equation, other task measure; read in the 解读 card of 3|b|a|7|b
- `/3|b|a|3|d|a`: (14) with another capital control
- `/3|b|a|3|e`: read with its estimate, the 解读 card of 3|b|a|8|b
- `/3|b|a|3|f|a`: (16) with added controls
- `/7|b|a|b`: read inline in the 解读 card of 7|b|a|c

Statements of the digest's own cards found wrong or doubtful while writing, then checked against the paper on 2026-12-19 (backup `D:\zt\backups\zt-before-econ10-corrections-20261219.sqlite3`):

- **Resolved:** the 1970–98 changes in `/3|b|a|4|d` (6.8, 11.5, −8.7, −4.3) are the 1998 CPS means minus the second 1970 Census means. They differ from the sums of the decade changes because the Census and CPS means of 1980 differ. The card now explains this.
- **Corrected:** `/3|b|a|5|c`, `|d` and `|e` and the table of `/3|b` said no standard error is given; Table III gives 4.74, 5.54 and 5.77.
