# Post-Digest Model Passes Report: `shleifer1986large`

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

Backup: `D:\zt\backups\zt-before-econ20-organize-20261221.sqlite3` (taken by the main session). Scratch: `D:\zt-digest\_post\econ20\shleifer1986large\`.

**Source divisions** (`book.zh.md`): 摘要; I. 引言; II. 大股东的价值; III. 公司控制权的其他机制; IV. 大股东的收购前交易; V. 作为大股东补贴的股利; 附录 (定理证明, 引理 1–4 证明, 命题 2–7 证明); 参考文献. Sections I–V have no subsections; the appendix has one subdivision per proof.

**Final top line** (Cards per branch):

| Top | Division | Cards |
| --- | --- | --- |
| 1 | I. 引言 (with 摘要) | 17 |
| 2 | II. 大股东的价值 (model `2|b`, 39 Cards) | 47 |
| 3 | III. 公司控制权的其他机制 | 5 |
| 4 | IV. 大股东的收购前交易 | 9 |
| 5 | V. 作为大股东补贴的股利 (model `5|b`, 15 Cards) | 23 |
| 6 | 附录 (12 proof branches + overview) | 17 |
| 7 | 术语表 | 48 |
| 8 | 参考文献 | 20 |

184 Cards before, 187 after: three new section Cards (§II, §III, §V). No demotes.

**Crossers and how they were settled.**
- Group 1 (old `1`) held §I, §II and §III in one chain: `1|c..1|c|1` stay under §I; `1|c|2..1|c|5` (§II) and `1|c|6..1|c|7` (§III) moved under new section Cards. The group lead `1` was rewritten as the §I Card.
- Group 2 (old `2`) held §IV, §V and the appendix theorem proof: `2|a..2|a|5` stay under the old lead, rewritten as the §IV Card; `2|a|6..2|a|11` and model `2|b` moved under a new §V Card; `2|a|12` (定理证明) moved to the appendix.
- Groups 3 and 4 were both appendix: old `3` was rewritten as the appendix lead, each proof became its own Side branch in source order (定理, 引理 1–4, 命题 2–7; two-Card proofs keep their Direct chain). The old group-4 lead stays as `6|h`, retitled 附录命题 4—7 证明概览, with links to the four proofs and a corrected position line.
- Model `1|d` (39 Cards; §II–§IV and appendix) filed whole under §II, where it starts → `2|b`. Model `2|b` (§V) → `5|b`. No model Card edited.
- The twelve §I Findings (`1|e..1|p`) now stand beside the note that reports them (`1|c|a`, 《财富》500 强样本) → `1|c|a|a..1|c|a|l`.

**Leads written** (all `rewrite`): `1` §I, `2` §II, `3` §III, `4` §IV, `5` §V, `6` 附录 (with 小节索引), `6|h` overview retitled, structure Card `1|q` and the root index rewritten to the new top line.

**Source corrections**: none needed. Spot checks against the source (456/354/15/15.4%/28.8%, 52/24, Dodd–Warner 18 of 71 = 25.4%, Dann 50 of 51, tax rates 0.069 vs 28%, Table 1) all agree.

**Gates**: `check.mjs` prints only the top line and `184 Cards before, 187 now` (three new section Cards); `zt-check --tree shleifer1986large`: no fault; `term-link relink`: cards_changed 1, complete true, refused 0; PlanOnly: cards_changed 0, complete true, cards_refused 0.

**Cited Links (2026-12-21).** The 另见 Links of the Cited list now point at the Card that holds the cited passage (map: `D:/zt-digest/_post/econ20/cited/shleifer1986large/map.json`; the line numbers are those of the bilingual source file that the Cited plan read). 52 place lines in 19 Cited Cards retargeted, 0 kept, 0 without a line number; Term Cards carry no such Links. Gates: term-link relink then -PlanOnly cards_changed 0, complete true, cards_refused 0; zt-check --tree no fault.

## Post-digest Stage 2: illustrate (2026-12-21)

**Backup**: `D:\zt\backups\zt-before-econ20-illustrate-20261221.sqlite3` (taken by the main session). Every write ran under `D:/zt-digest/_post/econ20/lockrun.mjs`.

**Heads and modules** (in `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\`):
- `shleifer1986large/2|b` (large-shareholder monitoring and cash tender offers): `shleifer1986large-2_b.mjs`. Four figures: the Model Card (three parts: the order of moves and each side's problem; the causal structure α, c_T, F, c(I) → π*(α) → Z^c(α) → I*(α) → takeover probability, V(α,q) and premium; the comparative statics: two formal d3-axis plots with a c_T slider, computed from (1)–(4) for F uniform on (0,1] and c(I) = 0.25 I²/2, which gives π*(α) = (1+2c_T)/(1+2α), Z^c = 2π* − 1, I* = min(1,(1−Z^c)²), V − q = I*(1−Z^c²)/2, plus panels for Propositions 1–7), `|a` (the three steps and condition (1) as L's net payoff against Z, 示意), `|a|b` (who knows what; the excluded channels), `|a|d` (L's payoff from tender offer, proxy fight and persuasion against Z, 示意; the Section IV trading step).
- `shleifer1986large/5|b` (dividends as a subsidy under differential taxes): `shleifer1986large-5_b.mjs`. Three figures: the Model Card (three parts: the two-period order of moves and both problems; the causal structure η₁, α₀, R, Ī, Z̄, c_T, c(Ī) → G(d,α₀) → d_min = d̄ → p_s(d_min,Ī) vs 1 → d*; eq. (6) at Table 1 example 1 with an η₁ slider, zero at d = 0.175 = the table's d*, read-outs d_min and p_s − 1, and bars of d*/R for the five Table 1 examples), `|a` (valuation table of a dollar of dividends and capital gains; the two-period timeline), `|a|b` (the period-1 branches; the excluded practices).

**直觉**: the digest's **直觉** sections on the five owned setting/assumption Cards (2|b|a, 2|b|a|b, 2|b|a|d, 5|b|a, 5|b|a|b) were read, found right and kept; neither model has a 定义 part. The criterion Cards 2|b|a|c and 5|b|a|c take no figure (optional).

**Gates**: `zt-check --model … --charts`: 2|b 4 charts in 39 Cards, 5|b 3 charts in 15 Cards, 0 lint faults, 0 Cards without a figure, 0 without a full 直觉. `verify.mjs --model`: both clean (0 render failures) in light and dark. `qa-box.mjs --key shleifer1986large`: 0/7 charts faulty. `term-link relink`: cards_changed 0, complete true, refused 0; PlanOnly: cards_changed 0, complete true, cards_refused 0. A rerun of `apply.mjs` prints `same` for all seven Cards.

## Claude's explanation cards (2026-12-21)

Backup: `D:\zt\backups\zt-before-econ20-explain-20261221.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|b` | formal | `2\|b\|c` | 6 | 8 |
| `5\|b` | formal | `5\|b\|c` | 3 | 1 |

20 cards in all. Gate: `explain-model.mjs check` 2 models, 20 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `2|b|a|b`: 假设卡不含显示式；私有信息与禁止稀释的作用已在 (2) 与定理的解读中说明
- `2|b|a|d`: 设定卡不含显示式；替代机制与事前交易已在 (5) 与 G̃(α) 的解读中说明
- `5|b|a`: 设定卡不含显示式；税务估值已在 p_s(d,I) 与 (6) 的解读中逐项说明
- `5|b|a|b`: 假设卡不含显示式；禁稀释与公开交易的作用已在 p_s(d,I) 与 G(d,α) 的解读中说明

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** critic reread of Claude's drafts 001–005 (`2|b|c`, `2|b|a|e`, `2|b|a|c|a`, `2|b|a|1|a|b`, `2|b|a|1|b|b`): every number recomputed against conditions (1), (2), (3) and the uniform example (π*=1.1/(1+2α), Z^c=2π*-1, 0.917/0.833, 0.786/0.571, 0.688, 0.55, research return 0.0069 vs 0.046, 0.729, 0.76, 0.019) and all are right; the derivation of (1) is right. Two statements were imprecise and were rewritten and applied: in 001 the chain step on Proposition 7 now states its condition (holdings below c_T/Z_max: buying at market value only makes L worse), and in 003 the α→0 bullet now says only π≥Z_max satisfies (2), at which no type bids, so there is no takeover (it had said 'unless π≥Z_max, no one sells').
