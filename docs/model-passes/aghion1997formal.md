# Post-Digest Model Passes Report: `aghion1997formal`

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

Backup: `D:\zt\backups\zt-before-econ25-organize-20270101.sqlite3` (made by the main session before the batch).

**Source divisions** (`book.zh.md` headings): 摘要, §I 引言, §II 模型, §III 失控与主动性之间的基本权衡, §IV 最优的正式权威配置 (A 激励视角, B 参与视角, C 可检验含义 with C.1 相对支付意愿 and C.2 主动性, D 中间配置 with D.1 或有授权 and D.2 向中间人授权, E 权威与沟通), §V 委托人拥有正式权威时有利于主动性的因素 (A 控制幅度与超载, B 绩效衡量, C 多个委托人, D 声誉与克制, E 紧迫性, F 检验实际权威的决定因素), §VI 总结, 参考文献. No appendix.

**Final top line** (Cards in each branch, from `check.mjs`):

| Top Card | Division | Cards |
|---|---|---|
| `/1` | 摘要 + §I 引言 (摘要 note `/1|c` heads the §I chain; structure Card `/1|e`) | 11 |
| `/2` | §II 模型 (note chain `/2|a`, base Model Card `/2|b`) | 52 |
| `/3` | §III 基本权衡 (note chain `/3|a`) | 5 |
| `/4` | §IV (`/4|a` intro, A `/4|c`, B `/4|d` with Model Card `/4|d|a`, C `/4|e`, D `/4|f`, E `/4|g` with Model Card `/4|g|a`) | 54 |
| `/5` | §V (`/5|e` intro, A `/5|f` with Model `/5|f|b`, B `/5|g` with Model `/5|g|a`, C `/5|h` with Models `/5|h|a` and `/5|h|b`, D `/5|i`, E `/5|j` with Model `/5|j|a`, F `/5|k`) | 93 |
| `/6` | §VI 总结 | 2 |
| `/7` | 术语表 | 67 |
| `/8` | 参考文献 | 27 |

**Crossers and how they were settled.** Digest group 1 held 摘要 + §I, §II and §III in one Direct chain: its head stayed as the §I Card, and two new top Cards were inserted for §II and §III, each taking its part of the chain as a Side branch; the base Model Card (38 Cards, whole) went under §II, where its setting starts. Group 2 (§IV to D.1) became the §IV Card; its single chain was split into the §IV intro and the A, B, C (C.1, C.2) and D.1 subsections. Group 3 held §IV.D.2, §IV.E, §V intro, §V.A and §V.B: D.2 and E (with the communication Model Card) went to §IV, and the head became the §V Card. Group 4 held §V.C–F and §VI: C–F (with three Model Cards) went to §V, and the head became the §VI Card over the summary note. The concept Model Card `权威分割与正式权威克制声誉机制` covers §V.C and §V.D; it stands under §V.C, where it starts. Every Model Card kept its size.

**Leads.** rewrite: `/1` (§I), `/2` (§II), `/3` (§III), `/4` (§IV), `/5` (§V), `/6` (§VI); root index and structure Card `/1|e` rewritten to the new top line. demote: §IV.C (`/4|e`; the old C intro note is now `/4|e|a`) and §IV.D (`/4|f`; the old D.1 head is now `/4|f|a`). The Card count rose from 308 to 312: two inserted top Cards (§II, §III) and two demote summaries.

**Source corrections.** None made. The notes were read for placement against the source headings. No plain contradiction of the source was seen, but the notes were not audited line by line.

**Gates.** `check.mjs aghion1997formal org/aghion1997formal.tree.json`: no fault (only `308 Cards before, 312 now`, explained above). `zt-check --tree aghion1997formal`: no fault. `term-link -Step relink`, then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2027-01-01).** The `第 n 行` numbers count lines of the bilingual source (scholar file 4691, 935 lines), so `map.json` uses its headings, with footnote and remark lines mapped to the notes that hold them (footnotes 4, 6, 13, 14, 16, 27 and the two §V.B remarks). Of 66 place lines in Cited Cards, 44 were retargeted (18 Cards edited), 22 already named the right Card (§I lines), 0 were kept as finer Links, and 1 prose line without a line number was left as it was (`8|m`). `addlink.mjs plan` found 0 place lines without a `另见` Link. After the edits: relink and `-PlanOnly` `cards_changed` 0, `complete` true, `cards_refused` 0. `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-illustrate-20270101.sqlite3` (made by the main session before the batch).

This section covers the first four formal Model Cards. The other three formal models (`5|g|a`, `5|h|a`, `5|j|a`) and the book-level term-link relink are done by a later agent.

| Head | Module (`C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\`) | Figures | 直觉 written |
|---|---|---|---|
| `2|b` | `aghion1997formal-2_b.mjs` | 6 (Model Card in 3 parts; `|a`, `|a|b`, `|a|c`, `|a|d`, `|a|e`) | 2 rewritten (`|a|b`, `|a|c`) |
| `4|d|a` | `aghion1997formal-4_d_a.mjs` | 3 (Model Card in 3 parts; `|a`, `|a|b`) | 0 |
| `4|g|a` | `aghion1997formal-4_g_a.mjs` | 3 (Model Card in 3 parts; `|a`, `|a|b`) | 0 |
| `5|f|b` | `aghion1997formal-5_f_b.mjs` | 4 (Model Card in 3 parts; `|a`, `|a|b`, `|a|c`) | 0 |

**Figures.** The paper gives no numbers and no figure, so every axis chart is computed from the model's own equations with stated illustrative forms and its caption says 示意. `2|b` part 3: the reaction curves (5)–(8) with `g_i'(x)=0.6x/(1-x)` and `B=b=1`, sliders for α and β, both equilibria marked (`E`, `e`, `E^d`, `e^d`). `4|d|a` part 3: the boundary of rule (9) as a ray of slope `1/μ` in the plane of the two stakes, with a μ slider. `4|g|a` part 3: (10) and (11), each divided by its own positive factor `b·dE/dK`, against β, with the crossing at `β=e`. `5|f|b` part 3: the symmetric equilibrium (15)–(16) and the two terms of (17) against `m`, with `g_P'(s)=0.4s`, `g_A'(e)=e/(1-e)`, `α=0.5`, `B=b=1` and an `f` slider. No `m*` is marked: with these forms the optimum sits where `E` reaches 1, and the paper does not prove that an interior optimum exists (limits card `5|f|b|b`). No card had a digest chart before.

**直觉.** The digest's sections were kept on every setting and 定义 card, except the 怎样进入模型 lines of `2|b|a|b` and `2|b|a|c`, which stated a chapter's result. Those two were rewritten to name only the chapter's use.

**Gates.** `zt-check --model <head> --charts`: 6/3/3/4 charts, 0 lint faults, 0 cards without a figure, 0 without a full 直觉. `verify.mjs --model <head>`: clean in light and dark for all four (0 lint faults, 0 render failures). `check-settings.mjs <head>`: `settings: all in the setting part, as a dependency tree` for all four. The advice `balance: H|a|d states 12 things` on `2|b` comes from the **设定** text, which the pass did not change. `qa-box.mjs --key aghion1997formal`: the 16 charts of this pass have 0 faults. 2 of 18 charts are faulty. Both are old digest charts in `5|h|a|a|2` (clipped ×2) and `5|j|a|a|1` (text-overlap), which belong to the later agent's models. The render gate (`renderrun.mjs`) ran every render, one at a time.

### Stage 2, second part: `5|g|a`, `5|h|a`, `5|j|a` and the book-level gates (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-illustrate-20270101.sqlite3` (the same backup as above).

| Head | Module (`C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\`) | Figures | 直觉 written |
|---|---|---|---|
| `5|g|a` | `aghion1997formal-5_g_a.mjs` | 4 (Model Card in 3 parts; `|a`, `|a|b`, `|a|c`) | 1 rewritten (`|a|b`) |
| `5|h|a` | `aghion1997formal-5_h_a.mjs` | 4 (Model Card in 3 parts; `|a`, `|a|b`; chapter `|a|2` rebuilt) | 0 |
| `5|j|a` | `aghion1997formal-5_j_a.mjs` | 4 (Model Card in 3 parts; `|a`, `|a|b`; chapter `|a|1` rebuilt) | 0 |

**Figures.** The paper gives no numbers and no figure, so every curve is computed from the model's own equations with stated illustrative forms, and its caption says 示意. `5|g|a` part 3: `E(w)` and `e(w)` from (18)–(19), and the two terms of (20) with an α slider, for `u(w)=1-e^{-10w}`, `g_P'(E)=2E`, `g_A'(e)=e/(1-e)`, `B=1`, `b=0.6`, on the inconsistent zone `[0,u^{-1}(b)]`. For small α the wage-bill term lies above the initiative term everywhere, so the optimal wage in that zone is zero. For large α the two terms cross. `5|g|a|a|c` plots `B̃` and the two pieces of `b̃` with the switch at `u(w)=b`. `5|h|a` part 3 and chapter `5|h|a|a|2`: (5'')–(6'') in the `(ℰ,e)` plane for `n=1` and `n=3`, with a quadratic cost (the principal curve shifts left and `e` rises) and the threshold cost `E_0=0.3` (the vertical line shifts right and `e` falls), for `g_A'(e)=e/(1-e)`, `b=2`, `B=1`, `α=0.5`. `5|h|a|a` plots the exact `ℰ=1-(1-E)^n` for `n=1,2,4`. `5|j|a` part 3 and chapter `5|j|a|a|1`: both sides of (21) against `S`, with sliders for `T` and α, for `F(τ)=1-1/(1+τ)` and `r=0.2`, with the crossing for `T` and for `T/2` marked. When the left side is above the right side at `S=0`, the crossing is at the corner `S=0`. The criterion cards (`5|g|a|a|d`, `5|h|a|a|c`, `5|j|a|a|c`) got no figure. The figure is optional on such cards.

**Old digest charts rebuilt.** `5|h|a|a|2` (hand-drawn panels with bare axes, clipped twice) and `5|j|a|a|1` (bare axes, text overlap) were replaced in place with kit plots that keep their message.

**直觉.** The digest's sections were kept, except `5|g|a|a|b`. Its old 是什么 line described the setting card's content and not the two assumptions of the card (simultaneous information gathering, and centralisation because full delegation is not optimal). It was rewritten.

**Gates.** `zt-check --model <head> --charts`: 4/4/4 charts, 0 lint faults, 0 cards without a figure, 0 without a full 直觉. `verify.mjs --model <head>`: clean in light and dark for all three (0 lint faults, 0 render failures, 0 missing). `check-settings.mjs <head>`: `settings: all in the setting part, as a dependency tree` for all three. `check-premises.mjs`: `5|h|a` has none. On `5|g|a` the one hit is in the **设定** text, which this pass did not change. On `5|j|a` the one hit is the plot script of chapter `|a|1`, which contains `(0)`. It is not a premise. `zt-digest term-link -Step relink -CitationKey aghion1997formal` (under `lockrun.mjs`): `cards_changed` 3, `links_added` 6, `complete` true, `cards_refused` 0. Then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0. `qa-box.mjs --key aghion1997formal`: 28 charts, 0 faulty, 0 faults. Every render went through `renderrun.mjs`, one at a time. Every write went through `lockrun.mjs`.

## Claude's explanation cards (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-explain-20270101.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|b` | formal | `2\|b\|c` | 4 | 5 |
| `4\|d\|a` | formal | `4\|d\|a\|c` | 2 | 1 |
| `4\|g\|a` | formal | `4\|g\|a\|c` | 2 | 1 |
| `5\|f\|b` | formal | `5\|f\|b\|c` | 3 | 0 |
| `5\|g\|a` | formal | `5\|g\|a\|c` | 2 | 1 |
| `5\|h\|a` | formal | `5\|h\|a\|c` | 2 | 2 |
| `5\|h\|b` | concept | `5\|h\|b\|b` | 0 | 2 |
| `5\|j\|a` | formal | `5\|j\|a\|c` | 2 | 1 |

38 cards in all. Gate: `explain-model.mjs check` 8 models, 38 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `5|h|a|a|2|c`: the title linked `4|c` (the incentive view of delegation, eqs. (7)–(8)); it now links `5|h|b`, the concept model of split authority that the body and the Model Card's structure list already name (Section V.C, sections/s10.md:19).
