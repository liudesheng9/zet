# Post-Digest Model Passes Report: `holmstrom1997financial`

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

**Source divisions** (`book.zh.md` headings): 摘要, §I 引言, §II 基础模型 (II.1 实体部门, II.2 金融部门, II.3 投资者), §III 固定投资规模 (III.1 直接融资, III.2 间接融资, III.3 认证与中介, III.4 信贷市场均衡, III.5 资本供给变化), §IV 可变投资规模 (IV.1 企业规划问题, IV.2 资本市场均衡, IV.3 资本供给变化 with the heading 命题 2 inside it, IV.4 内生监督), §V 结语, 参考文献. No appendix.

**Final top line** (Cards in each branch, from `check.mjs`):

| Top Card | Division | Cards |
|---|---|---|
| `/1` | 摘要 + §I 引言 (摘要 note `/1|c` heads the §I chain; structure Card `/1|e`) | 12 |
| `/2` | §II (intro `/2|a`, II.1 `/2|b`, II.2 `/2|c`, II.3 `/2|d`, Model Card `/2|e`) | 42 |
| `/3` | §III (III.1 `/3|a` … III.5 `/3|e`) | 23 |
| `/4` | §IV (intro `/4|a`, IV.1 `/4|b`, IV.2 `/4|c`, IV.3 `/4|d`, IV.4 `/4|e`) | 21 |
| `/5` | §V 结语 | 5 |
| `/6` | 术语表 | 77 |
| `/7` | 参考文献 | 30 |

**Crossers and how they were settled.** Digest group 1 held 摘要 + §I and §II: its head stayed as the §I Card. The §II chain and the formal Model Card (35 Cards, whole) went to the group 3 top Card, which moved up to second place and became the §II Card. Group 2 (§III.1–III.3) became the §III Card, and its one chain was split into the III.1, III.2 and III.3 subsections. Group 3 held §III.4, §III.5, the §IV intro and §IV.1: III.4 and III.5 went to §III, and the §IV intro and IV.1 went to §IV. Group 4 (§IV.2–IV.4) became the §IV Card, with its chain split into IV.2, IV.3 and IV.4 and reordered after the §IV intro and IV.1. Group 5 is §V. The Model Card spans §II–§IV; it stands under §II, where its setting starts, and kept its size.

**Leads.** rewrite: `/1` (§I), `/2` (§II), `/3` (§III), `/4` (§IV), `/5` (§V); root index and structure Card `/1|e` rewritten to the new top line. No demote: no subsection has subdivisions of its own. The Card count is unchanged (211).

**Source corrections.** None made. The notes were read for placement against the source headings. No plain contradiction of the source was seen, but the notes were not audited line by line.

**Gates.** `check.mjs holmstrom1997financial org/holmstrom1997financial.tree.json`: no fault. `zt-check --tree holmstrom1997financial`: no fault. `term-link -Step relink`, then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2027-01-01).** The `第 n 行` numbers count lines of the bilingual source (scholar file 6973, 1,059 lines), so `map.json` uses its headings, with footnote lines mapped to the notes that hold them (footnotes 1–3, 5–6, 12, 16, 19 and the solvency-regulation paragraph). Of 79 place lines in Cited Cards, 77 were retargeted (29 Cards edited), 2 already named the right Card (§V lines), 0 were kept as finer Links, and 0 had no line number. `addlink.mjs plan` found 0 place lines without a `另见` Link. After the edits: relink and `-PlanOnly` `cards_changed` 0, `complete` true, `cards_refused` 0. `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-illustrate-20270101.sqlite3`. Head: `holmstrom1997financial/2|e` (formal). Module: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\holmstrom1997financial-2_e.mjs`.

**Figures (7).** The Model Card has three parts: the two-period order of moves with each party's problem and the chapter order; the causal structure from `K_f`, `K_m`, `S(γ)` through `(γ, β)` and the two net-worth thresholds to total investment and the solvency ratios; and Figure IV rebuilt as a `plot()` of `γ(K_u)K_u` against `m(K_f+K_m+K_u)` with sliders for the three capital stocks and read-outs of `γ`, `β`, `r_f`, `r_m` from (16)–(17), beside the Proposition 2 direction table. The paper gives no numbers, so the curve uses stated values (`m = 1`, `p_H c/Δp = 0.2`, `γ(K_u) = γ_0 + 0.5K_u`) and the caption says 示意. Setting cards: `|a` (three parties, funding flows, the funding gap `I − A`), `|a|b` (Figure I table of project versions, monitoring removes the B project), `|a|c` (the shock θ on [0,1] with `p_L`, `p_H`, three exclusion conditions), `|a|d` (net-worth line split by the two thresholds, two market-clearing conditions), `|a|e` (the variable-investment programme, the split of `RI`), `|a|f` (`b(c)` and concave `R(I)`, 示意).

**直觉.** 0 new: the digest's 直觉 on `|a`, `|a|b`, `|a|c`, `|a|e`, `|a|f` were read and kept. No 定义 part in the model. The existing artifact images (Figures II–IV) are unchanged.

**Gates.** `zt-check --model holmstrom1997financial/2|e --charts`: 7 charts in 35 Cards, 0 lint faults, 0 Cards without a figure, 0 without a full 直觉. `verify.mjs --model`: 0 lint faults, 0 render failures, light and dark. `qa-box.mjs --key holmstrom1997financial`: 0/7 charts faulty. `check-settings.mjs`: `settings: all in the setting part, as a dependency tree`. `term-link -Step relink`, then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

## Claude's explanation cards (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-explain-20270101.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|e` | formal | `2\|e\|c` | 10 | 3 |

14 cards in all. Gate: `explain-model.mjs check` 1 models, 14 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Left as it is:** `2|e|a|1|a` (condition (3) sign), `2|e|a|3|a` (footnote 17 units) and `2|e|a|f` (U(I) bracket): each source card already carries a note with the correct algebra (存疑注记 / 上式保留原文写法 …), so nothing was changed.
