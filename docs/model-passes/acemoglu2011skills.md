# Post-Digest Model Passes Report: `acemoglu2011skills`

- Owner: Xingtong Chen
- Generated: 2026-12-19 21:38 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=4 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=22, same_true=0, synced_terms=0 / 36 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ10-organize-20261219b.sqlite3`.

**Source divisions.** Abstract, §1 Introduction, §2 An overview of labor market trends (§2.1 to §2.5, with seven unnumbered parts in §2.5), §3 The canonical model (§3.1 to §3.6), §4 A Ricardian model of the labor market (§4.1 to §4.8), §5 Comparative advantage and wages: an empirical approach, §6 Concluding remarks, §7 Data appendix, Theoretical appendix (uniqueness in Proposition 5). The tables and figures are printed at the end and form no division.

**Top line (Cards).** 1 §1 引言 (12, with the cover and abstract) · 2 §2 劳动力市场趋势概览 (295) · 3 §3 经典模型 (111) · 4 §4 劳动力市场的李嘉图模型 (137) · 5 §5 比较优势与工资 (40) · 6 §6 结论性评述 (14) · 7 §7 数据附录 (9) · 8 理论附录 (4) · 9 术语表 (144) · 10 参考文献 (131).

**Model Cards (all whole, same part counts before and after).**

| Before | After | Cards |
|---|---|---|
| `4\|b` | `2\|d\|b` | 21 |
| `7\|b` | `2\|f\|c\|b` | 5 |
| `8\|b` | `2\|f\|d\|b` | 21 |
| `11\|b` | `2\|f\|g\|b` | 16 |
| `12\|b` | `2\|f\|h\|b` | 24 |
| `13\|b` (formal) | `3\|c\|b` | 20 |
| `14\|b` | `3\|e\|b` | 19 |
| `14\|c` | `3\|e\|c` | 17 |
| `17\|b` (formal) | `4\|b` | 45 |
| `30\|b` | `5\|b` | 17 |

**Crossers.**
- Old group 3 (§2 to §2.2): the head stays the lead of §2; its notes went to new leads for §2.1 and §2.2.
- Old groups 6 to 12 are the parts of §2.5 and stand under one new §2.5 lead.
- Old group 13 (§3, §3.1): the head became the §3 lead; §3.1 has a new lead. The model `13|b` also covers §3.4 and is filed in §3.1, where it starts.
- Old group 14 (§3.2, §3.3): the §3.2 note became its own division head; the group head is the §3.3 lead.
- Old group 16 (§3.5, §3.6): §3.5 has a new lead; the group head is the §3.6 lead.
- Old group 17 (§4, §4.1): the head became the §4 lead; §4.1 has a new lead. The model `17|b` spans §4 to §4.8 and stays directly under §4.
- Old groups 18 to 21 stand under §4.2; old groups 23 to 25 stand under a new §4.4 lead.
- Old groups 32 and 33 stand under §7.
- Old group 34 (theoretical appendix, tables, figures): the proof stays; its 33 table and figure notes went to the notes that discuss them. The note on Figures 24 to 26 serves §4.3 and §4.4 and is filed in §4.4. The note on Table 2 is filed with the part on occupations in wage determination, which cites it.
- All Finding Cards that were Side branches of a group head are now Side branches of the note that reports them.
- Footnote Cards went to the note with their marker: 24 to §2.4, 30 to the occupational-structure part, 56 to §3.1.

**Leads.** 42 texts written, including the structure Card `1|c`; the root index is also rewritten. Seven new summary Cards: §2.1, §2.2, §2.5, §3.1, §3.5, §4.1, §4.4 (891 Cards became 898). No old head was demoted. The §3.2 head keeps its text and has a new title.

**Source corrections.** No wrong number or sign was found in the non-model Cards. `3|c|a|6|a`: the source line now says the marker of footnote 56 is in §3.1 and the note is printed in §3.2, and the opening clause follows. `2|f|b|b|6|e`: the opening clause, which the move made false, is replaced.

**Gates.** Relink: `ok` true, `complete` true, `cards_changed` 3, `links_added` 2, `cards_refused` 0. PlanOnly after it: `cards_changed` 0, `links_added` 0, `complete` true, `cards_refused` 0. `zt-check --tree acemoglu2011skills`: no fault, exit 0. `check.mjs`: "891 Cards before, 898 now", explained by the seven new leads.

## Post-digest Stage 2: illustrate (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ10-illustrate-20261219.sqlite3`.

**Models.** Modules in `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\`.

- `acemoglu2011skills/3|c|b`, module `acemoglu2011skills-3_c_b.mjs`: 11 figures, 1 new 直觉 (`|a|c`, the equilibrium definition).
- `acemoglu2011skills/4|b`, module `acemoglu2011skills-4_b.mjs`: 17 figures, 1 new 直觉 (`|a|c`, the equilibrium definition).

The other setting Cards kept their 直觉.

**Axis charts, `3|c|b`.** Relative demand and vertical relative supply in logs with sliders for supply, technology and σ (Model Card part 3, `|a|2`), the CES isoquant (`|a`), the market for high skill (`|a|c`), the technology trend (`|a|e`), both wages against H/L (`|a|1|a`), the two elasticities (`|a|2|a`), premium growth against supply growth with the paper's estimates 0.027 and −0.612 (`|a|2|b`), the college premium against ω (`|a|3|a`).

**Axis charts, `4|b`.** Relative unit costs over tasks with I_L and I_H (Model Card part 3, `|a|1|a`, `|a|4|a`), the two no-arbitrage curves after Figure 22 (`|a|2|a`, `|a|3|a`, `|a|4|a`), relative effective demand and supply after Figure 23 (`|a|2|a`), relative wages against A_H and against the machine interval (`|a|3|a`, `|a|4|b`), the two effects on w_M (`|a|3|b`), the linear special case (`|a|d`, `|a|2|b`), comparative-advantage ratios (`|a|b`), the rotated α_H curve (`|a|e`), skill endowments and self-selection (`|a|f|a`, `|a|6|a`), weak and strong bias (`|a|g`). The paper draws Figures 22 to 26 without numbers, so the computed curves use an example economy, and the captions state its parameter values.

**Placement.** In `3|c|b|a|2|b` the chart stands after **为什么**, with no **说明** heading: the added section took the Card over the R13 limit (25 parts > 24).

**Gates.** `zt-check --charts`: `3|c|b` 11 charts in 20 Cards, `4|b` 17 charts in 45 Cards, both with 0 lint faults, 0 Cards without a figure, 0 without a full 直觉. `zt-check --skip-shared`: 0 faults in both. `verify.mjs`: 0 lint faults, 0 render failures, light and dark. `qa-box.mjs --key acemoglu2011skills`: 0 of 29 charts with a fault (one chart is outside these two models). Relink and PlanOnly: `cards_changed` 0, `cards_refused` 0, `complete` true. `zt-check --tree`: no fault.

Charts outside a formal model, 2026-12-19: `2|f|c|b|a|1` is redrawn as svg with the chart kit. Backup: `D:\zt\backups\zt-before-plane-axes-20261219.sqlite3`.
