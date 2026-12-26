# Post-Digest Model Passes Report: `delong1990noise`

- Owner: Xingtong Chen
- Generated: 2026-12-25 11:29 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=False |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 0 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-organize-20261226.sqlite3` (made by the main session). Work folder: `D:\zt-digest\_post\econ40\delong1990noise\`.

**Source divisions** (`book.zh.md`): 摘要与引言 (no heading of its own); I 作为风险来源的噪声交易 (A 模型, B 定价函数, C 经济解释); II 噪声交易者与老练投资者的相对收益 (A, B, C); III 信念模仿 (A, B, C); IV 噪声交易与资产市场行为 (A 波动性与均值回归, B 封闭式共同基金, C Mehra-Prescott 之谜, D 长期投资期限, E 公司金融); V 结论. No appendix.

**Final top line** (Cards per top Card): `1` 摘要与引言 (10, holds the structure Card `1|e`); `2` §I (78, with the Model Card); `3` §II (13); `4` §III (14); `5` §IV (40); `6` §V (6); `7` 术语表 (88); `8` 参考文献 (48). Card count unchanged (no new Card).

**Crossers.** All five content groups crossed sections. Group 1 (引言 + §I.A–B) was cut at §I (`1|c|7`); group 2 (§I.C + §II.A–B) at §II (`2|a|5`); group 3 (§II.C + §III.A–B) at §III (`3|a|2`); group 4 (§III.C + §IV.A–B) at §IV (`4|a|3`); group 5 (§IV.C–E) stayed whole but moved into §IV. Each old group summary became the lead of the section that now holds it: `2` → §I, `3` → §II, `4` → §III, `5` → §IV. Two footnotes moved beside the note that carries their marker: 脚注 5 续 (old `2|a|1|a`) beside the §I.B note `2|c`, 脚注 7 (old `3|a|b`) beside the §II.B note `3|c|2`. Section preambles (§I, §II, §III, §IV) stand as the first Side branch of their section.

**Models after the move:** `delong1990noise/2|e` (formal, 噪声交易者风险迭代世代模型, filed in §I where it starts) and `delong1990noise/5|g` (concept, 特质性噪声交易者风险与公司金融, last Side branch of §IV after §IV.E). No model Card was edited.

**Leads.** rewrite: `1` (§引言), `2` (§I), `3` (§II), `4` (§III), `5` (§IV), `6` (§V), each from a digest group summary to a section summary with 小节索引 where the section has subsections. No demote. The root index and the structure Card `1|e` were rewritten to the new top line.

**Source corrections:** none.

**Gates.** `check.mjs`: top line as above, no fault (Card count unchanged). `zt-check --tree delong1990noise`: no fault. Term relink: `cards_changed 6, links_added 66`; `-PlanOnly`: `cards_changed 0, complete true, cards_refused 0`.

**Cited Links (2026-12-26).** Line numbers count the bilingual source (scholar 5333). Retarget: 96 place lines changed to the subsection that holds the passage, 50 already correct (引言 → `1`, §V → `6`), 0 without a line number, 36 Cards edited. Added Links: none needed (0 place lines without `另见`). Relink `-PlanOnly` afterwards: `cards_changed 0, complete true, cards_refused 0`; `zt-check --tree`: no fault.


## Post-digest Stage 2: illustrate (2026-12-26)

Backup before the stage (made by the main session): `D:\zt\backups\zt-before-econ40-illustrate-20261226.sqlite3`. Lock tag `ill-A1`; every box write ran under `D:/zt-digest/_post/econ40/lockrun.mjs`.

**Head.** `delong1990noise/2|e` (formal Model Card). **Module:** `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\delong1990noise-2_e.mjs`.

**Figures: 8 Cards.** Model Card `2|e` (三部分: 两期与求解顺序; 因果结构; 收益差 (18) against $\rho^*$ and share dynamics (22) against $\mu_t$, computed from the equations with sliders; the paper gives no calibration, so the axes are 示意 with named ticks only); settings `|a`, `|a|b`, `|a|c`, `|a|d`, `|a|f`, `|a|f|a`, `|a|g`. **直觉:** 0 added; every owned setting card already had a full 直觉.

**Gates.** `zt-check --model --charts`: "8 chart(s) in 59 card(s); 0 lint fault(s); 0 card(s) without a figure; 0 card(s) without a full 直觉". `verify.mjs`: same, "0 render failure(s)", light and dark. `qa-box.mjs --key delong1990noise`: 8 charts, 0 faults. Term relink and `-PlanOnly`: `complete true, cards_changed 0, cards_refused 0`. `check-settings.mjs`: "settings: all in the setting part, as a dependency tree".

## Claude's explanation cards (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-explain-20261226.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|e` | formal | `2\|e\|d` | 15 | 4 |
| `5\|g` | concept | `5\|g\|b` | 0 | 1 |

22 cards in all. Gate: `explain-model.mjs check` 2 models, 22 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **The paper's own statement, note already present:** `2|e|a|3|b` equation (27): the PDF (p. 721) prints μ² inside the bracket while the other terms and equation (21) use μ_t; the card copies the equation and already notes that μ_t² is meant.
- **The paper's own statement, note already present:** `2|e|a|3|b` equation (30): the PDF (p. 722) prints (ρ* + σ_ρ²)² in the numerator; setting the discriminant of (28)·μ to zero gives (ρ*² + σ_ρ²)² (recomputed). The card copies the equation and already notes the missing square.
- **The paper's own statement, note already present:** `2|e|a|4|c` equation (33): the PDF (p. 730) prints 2γμσ_ρ² in the numerator; the expectation of (12) gives 2γμ²σ_ρ² (recomputed). The card copies the equation and already notes μ².
- **The paper's own statement, note already present:** `2|e|a|2|b`: the paper says noise traders get the same average realized utility at ρ* = x and ρ* = −x. Recomputed with the card's example (r = 1, 2γ = 1, μ = 1, σ_ρ = 1, x = 1): the noise traders' mean certainty equivalent is 0.125 − ρ*, so −0.875 at +x and 1.125 at −x; only the compensation (19) is symmetric. The card already states this and marks it as its own addition; no change.
