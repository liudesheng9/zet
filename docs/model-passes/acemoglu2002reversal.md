# Post-Digest Model Passes Report: `acemoglu2002reversal`

- Owner: Xingtong Chen
- Generated: 2026-12-19 21:39 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=18, same_true=0, synced_terms=0 / 27 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ10-organize-20261219b.sqlite3`. Work files: `D:\zt-digest\_post\econ10\acemoglu2002reversal\` (`b1.ops` to `b4.ops`, `leads.json`, `calls.json`, `cited.json`).

Source divisions: abstract, 1 Introduction, 2 Urbanization and population density (2.1–2.3), 3 Hypotheses (3.1–3.4), 4 The reversal of fortune (4.1–4.4), 5 The temperate drift, the timing of the reversal and industrialization (5.1–5.3), 6 Institutions and the making of the modern world income distribution (6.1, 6.2), 7 Conclusion, 8 References, Appendix A (1 to 4, with sections by continent).

Final top line (Cards with their branches; 654 Cards before, 656 now, the two new Cards are the leads of §3 and A.2):

| Card | Division | Cards |
|---|---|---|
| `/1` | 1 引言, with 摘要 `/1\|a` and the structure Card `/1\|c` | 17 |
| `/2` | 2 城市化与人口密度 | 86 |
| `/3` | 3 假说 | 68 |
| `/4` | 4 命运的逆转 | 97 |
| `/5` | 5 温带漂移、逆转的时点与工业化 | 22 |
| `/6` | 6 制度与现代世界收入分配的形成 | 88 |
| `/7` | 7 结论, with the bibliography description `/7\|b` | 11 |
| `/8` | 附录 A | 72 |
| `/9` | 术语表 | 66 |
| `/10` | 参考文献 | 128 |

Crossers (old group numbers):

- Group 8 held §3.4 and §4.1. The §3.4 chain, its model and its Findings went to the new §3 Card. The head became the §4 lead.
- Group 9 held §4.2 and §4.3. The §4.2 note stands under §4 with its Findings. The head became the §4.3 lead.
- Group 10 held §4.4 and §5.1. The §4.4 note went to §4. The head became the §5 lead.
- Group 13 held the opening of §6 and §6.1. The head became the §6 lead, and §6.2 (group 14) went under it.
- Group 17 held A.1 and the first part of A.2. The head became the appendix lead. A new A.2 Card holds the conversion method, the Americas, Asia, the Pacific and Africa.
- Group 19 held the Pacific and Africa in 1500. Its head became the Africa lead, and the Pacific note stands beside it.
- Group 22 held the method and the Americas of A.4. Its head became the Americas lead.
- Group 24 held the Pacific and Africa in 1000 and all table and figure notes. Its head became the A.4 lead. Each table or figure note went to the note that discusses it: table 1 and appendix table A1 to §2.1, table 2, figure 3 and appendix figures A1–A2 to §2.2, table 3 and figure 4 to §3.4, tables 4 and 5 and figures 1–2 to §4.1, table 6 to §4.2, table 7 and figure 4.3 to §4.3, table 8 to §4.4, figures 5 and 6 to §5.2, appendix table A3 to §5.3, table 9 to §6.1, table 10 to §6.2, appendix table A2 to A.1.

Calls that could go the other way: figures 1 and 2 are also shown in the introduction, appendix figure A2 belongs to §2.3 but shares a Card with A1, and appendix table A2 is also cited in §2.1.

Models after the move: `/2|b|a`, `/2|d|b` (formal), `/3|a|b`, `/3|b|b`, `/3|d|b`, `/4|a|d`, `/6|a|1|a`, `/6|b|b`, all at level 3 except `/6|a|1|a` at level 4. Old addresses: `3|b`, `4|b`, `5|b`, `6|b`, `8|b`, `8|c`, `13|b`, `14|b`.

Leads, all by rewrite: `/1`, `/1|a`, `/2`, `/3` (new), `/4`, `/4|c`, `/5`, `/6`, `/8`, `/8|b` (new), `/8|b|e`, `/8|c`, `/8|d`, `/8|d|b`, the structure Card `/1|c`, and the root index. The other subsection heads got titles with the source's number.

Corrections: two notes on Asia in the year 1000 named the 1500 section "附录 A.1", and it is A.2. Position lines and the source Links of 37 Findings now name the right section. The "另见" Links of 41 Cited Cards (126 lines) now reach the section or the table note where the work is cited. No number or sign in a non-model Card was found to contradict the source.

Gates: `check.mjs` reports no fault, only "654 Cards before, 656 now". `zt-check --tree` says "no fault". `term-link` plan: `complete` true, `cards_changed` 0, `cards_refused` 0. No broken Link names this key.

## Post-digest Stage 2: illustrate (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ10-illustrate-20261219.sqlite3`. Skill `zt-model-illustrate`, all axis charts by the kit's `plot()`.

| Head | Module | Figures | 直觉 |
| --- | --- | --- | --- |
| `/2|d|b` | `modules\acemoglu2002reversal-2_d_b.mjs` | 5: the Model Card (3 parts), settings `|a` and `|a|b`, the criterion `|a|c`, and `|a|1|a` | 3: 2 written by the digest, read and kept, and 1 new on `|a|c` |

- Part 3 of the Model Card: one density reached by higher productivity and by a disturbance, with the two incomes marked on the axis. A second plot shows the line of steady states with a slider for rho. It is flat at rho = 1.
- `/2|d|b|a|1|a`: the digest's phase diagram is rebuilt with d3 axes, Chinese labels, and sliders for A and rho. The slider for A now ends at 1.65 (2.2 before), so that the steady state stays inside the axes at rho = 1.
- The paper gives no parameter values. The curves use theta = 0.4, lambda = 0.4 and subsistence income 0.8, the values of the earlier diagram, and each caption says 示意.

Gates: `zt-check --model … --charts`: "5 chart(s) in 17 card(s); 0 lint fault(s); 0 card(s) without a figure; 0 card(s) without a full 直觉". `verify.mjs`: 0 render failures in both themes. `qa-box.mjs`: 0 faulty of 7 charts. `zt-check --model --skip-shared`: faults 0. `zt-check --tree`: "no fault". `check-settings`, `check-model --stage final`, `check-network` and `check-premises` pass. `term-link`: relink and plan both give `complete` true, `cards_changed` 0, `cards_refused` 0. No broken Link names this key.

Charts outside a formal model, 2026-12-19: `3|a|b|a|2|a` and `3|b|b|a|1` are redrawn as svg with the chart kit. Backup: `D:\zt\backups\zt-before-plane-axes-20261219.sqlite3`.

## Claude's explanation cards (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ10-explain-20261219.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `/2|b|a` | empirical | `/2|b|a|c` | 2 | 5 |
| `/2|d|b` | formal | `/2|d|b|c` | 6 | 0 |
| `/3|a|b` | concept | `/3|a|b|b` | 1 | 1 |
| `/3|b|b` | concept | `/3|b|b|b` | 0 | 1 |
| `/3|d|b` | empirical | `/3|d|b|c` | 1 | 3 |
| `/4|a|d` | empirical | `/4|a|d|c` | 2 | 6 |
| `/6|a|1|a` | empirical | `/6|a|1|a|c` | 3 | 2 |
| `/6|b|b` | empirical | `/6|b|b|c` | 1 | 4 |

46 cards in all. Gate: `explain-model.mjs check` 0 faults; term-link plan: no change; `zt-check --tree` "no fault"; the formal models' other checks as before.

Optional parts without a card, with the reason:

- `/2|b|a|a|2|a`: variant of an explained spec: read in the card on the 1900 conversion (2|b|a|a|2)
- `/2|b|a|a|2|b|a`: only adds continent dummies to the explained Table 2 spec (2|b|a|a|2|b)
- `/2|b|a|a|2|b|b`: only adds period fixed effects; the fixed effects are read in the two-way estimate (2|b|a|a|4|e)
- `/2|b|a|a|2|b|b|a`: the two fixed effects are read in the estimate it gives (2|b|a|a|4|e)
- `/2|b|a|a|2|b|c`: same equation with other 1500 series; read in the five-series card (2|b|a|a|5|a)
- `/2|d|b|a|b`: parameter domain and constant productivity; the role of rho<1 and theta is read in the cards on equations (1) and (2) (2|d|b|a)
- `/3|b|b|a`: a classification without equation or result; explained in the 直觉 card of the model (3|b|b)
- `/3|d|b|a|3|a`: same equation with log density; read in the estimate card (3|d|b|a|4|c)
- `/3|d|b|a|3|b`: both proxies together; read in the joint-estimate card (3|d|b|a|4|d)
- `/3|d|b|a|3|c`: only adds latitude; read in the assumption card (3|d|b|a|2|a)
- `/3|d|b|a|3|d`: only adds years since independence to the explained spec (3|d|b|a|3)
- `/4|a|d|a|3|a`: only adds controls to the explained baseline (4|a|d|a|3); results read in the card on assumption 1 (4|a|d|a|2|a)
- `/4|a|d|a|3|b`: same equation with log density; read in the estimate card (4|a|d|a|4|f)
- `/4|a|d|a|3|b|a`: splits density into population and land; linked from the density estimate card (4|a|d|a|4|f)
- `/4|a|d|a|3|b|b`: same two-stage logic as the explained density-for-urbanization IV (4|a|d|a|3|d)
- `/4|a|d|a|3|c`: both proxies together; read in the IV estimate card (4|a|d|a|5|b) and in 3|d|b|a|4|d
- `/4|a|d|a|3|e`: regression of a later value on an earlier one; read in the two estimate cards (4|a|d|a|6|b, 4|a|d|a|6|c)
- `/6|a|1|a|a|3|a`: OLS form of the explained structural equation (3) (6|a|1|a|a|3)
- `/6|a|1|a|a|3|b|a`: drops Z from the explained 2SLS; the comparison is read in that card (6|a|1|a|a|3|b)
- `/6|a|1|a|a|3|b|b`: swaps Z for the share of Europeans; read in its estimate card (6|a|1|a|a|5|a)
- `/6|a|1|a|a|3|b|b|a`: variant of the European-share check, read in 6|a|1|a|a|5|a
- `/6|a|1|a|a|3|b|b|a|a`: OLS variant of the European-share check, read in 6|a|1|a|a|5|a
- `/6|b|b|a|3|a`: only drops country fixed effects from the explained equation (5) (6|b|b|a|3)
- `/6|b|b|a|3|b`: average institutions in place of yearly ones; read in the IV estimate card (6|b|b|a|4|d)
- `/6|b|b|a|3|b|a`: instrument for the interaction; read in its estimate card (6|b|b|a|4|d)
- `/6|b|b|a|3|b|a|a`: only adds the latitude interaction to that IV
- `/6|b|b|a|3|c`: log income in place of industrial output; read in its estimate card (6|b|b|a|4|e)

Statements of the digest's own cards found wrong or doubtful while writing, then checked against the paper on 2026-12-19 (backup `D:\zt\backups\zt-before-econ10-corrections-20261219.sqlite3`):

- **The paper's own statement, note added:** "three times richer" for a density ratio of seven. The elasticity −0.38 gives 7^0.38 ≈ 2.1; `/4|a|d|a|4|f` says so.
- **The paper's own statement, note added:** Table A1 gives log settler mortality as 1.7–6.2, while the same data reach about 7–8 in a figure of acemoglu2005institutions. `/6|a|1|a|a` and `/6|b|b|a` mark the upper limit as doubtful.
- **The paper's own statement, note added:** "10 points, about 40%" for Panel B. The estimate without fixed effects gives 40%, the two-way estimate 0.026 gives about 30%; `/2|b|a|a|4|e` says so.
- **Corrected:** the 关联 line of `/3|a|b` cited section 2; the geography hypothesis is in section 3.1.
