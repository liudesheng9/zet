# Post-Digest Model Passes Report: `imbens2008regression`

- Owner: Xingtong Chen
- Generated: 2026-12-28 21:55 UTC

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

## Post-digest Stage 1: literature organize (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-organize-20261228.sqlite3`.

**Source divisions.** 摘要; §1 引言; §2 精确与模糊断点回归设计 (2.1 基本概念, 2.2 精确断点回归设计, 2.3 模糊断点回归设计, 2.4 模糊断点回归设计与无混淆性, 2.5 外部有效性); §3 图形分析 (3.1–3.4); §4 估计：局部线性回归 (4.1–4.4); §5 带宽选择 (5.1, 5.2); §6 推断 (6.1–6.3); §7 设定检验 (7.1–7.6); §8 结论：实践指南摘要 (情形 1 SRD, 情形 2 FRD); 致谢; 参考文献. No appendix.

**Top line (Cards).** 1 §1 引言, with the 摘要 (4) · 2 §2 (42, with the formal model) · 3 §3 图形分析 (10, with the conceptual model) · 4 §4 估计 (5) · 5 §5 带宽选择 (4) · 6 §6 推断 (3) · 7 §7 设定检验 (8) · 8 §8 结论 (3) · 9 术语表 (74) · 10 参考文献 (43).

**Model Cards.** `1|d` is now `imbens2008regression/2|f` (formal, 28 Cards, level 2, under §2, where its source starts; it runs through §4–§6). `3|b` is now `imbens2008regression/3|e` (conceptual, 5 Cards, level 2, under §3, where its source starts; it runs through §7–§8).

**Crossers.**
- Old group 1 held the 摘要, §1, §2 and §3 in one Direct chain: split into top Cards 1, 2 and 3. Each subsection head of §2 and §3 is now a Side branch of its section summary, with its own chain (2.2: `2|b`→`2|b|1`; 2.3: `2|c`→`2|c|1`→`2|c|2`) and footnote Cards.
- Old group 2 held §4, §5 and §6 in one chain: split into top Cards 4, 5 and 6, one Side branch per subsection.
- Old group 3 held §7 and §8: split into top Cards 7 and 8. Its model `3|b` (§3, §7, §8) moved to §3, where its source starts.
- `6|b` covers §6.2 and §6.3 in one Card. It stays one Card, as the second Side branch of §6.

**Leads.** Rewritten: 1 (§1), 4 (§4) and 7 (§7), the three old group summaries. New summary Cards (demote): 2 (§2, old head `2|a` = §2.1), 3 (§3, old head `3|a` = §3.1), 5 (§5, old head `5|a` = §5 preamble), 6 (§6, old head `6|a` = §6.1), 8 (§8, old head `8|a` = 情形 1); 192 Cards became 197. The structure Card `1|e` and the root index are rewritten to the new top line.

**Source corrections.** None. `5|b` says a smaller $\delta$ brings the modified criterion closer to $Q(c,h)$; the source (§5.1) says the same, so the Card stays as it is.

**Gates.** `check.mjs`: "192 Cards before, 197 now" (the five new summaries), top line as above, no fault. `zt-check --tree imbens2008regression`: "no fault" (two runs outside the lock said "changing read view"; the run under the lock was clean). Relink: `ok` true, `complete` true, `cards_changed` 0, `cards_refused` 0. PlanOnly: the same.

**Cited Links (2026-12-28).** The `第 n 行` numbers count lines of the bilingual source file named in `cited/plan.json` (1,309 lines), not `book.zh.md`. `map.json` maps each heading to its subsection Card (or section Card, for §1, §6 and §8). 116 place lines in all: 6 retargeted (4 to `5|a`, 2 to `1|c`), 24 already right (§1), 82 lines without a 另见 Link got one (31 Cards, through `addlink.mjs`), and 4 lines whose text uses the word 另见 but had no Link got one by hand (`10|v` to `2|a`, `10|z` to `2|b`; `addlink.mjs` skips such lines). 1 prose line without a line number (`10|v`) was kept as it is. After the edits: relink `cards_changed` 0, `complete` true, `cards_refused` 0. PlanOnly: the same. `zt-check --tree`: "no fault".

## Post-digest Stage 2: illustrate (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-illustrate-20261228.sqlite3` (taken by the main session). Agent ill-B1 illustrated the one formal econometric Model Card, `imbens2008regression/2|f`, with `scripts/apply.mjs --write` under `lockrun.mjs imbens2008regression`. Module: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\imbens2008regression-2_f.mjs`.

Figures (8): the Model Card has three parts: (1) the order of estimation (SRD/FRD setting, continuity, bandwidth and kernel, local linear fit, FRD ratio, inference); (2) the causal structure from X through 1{X ≥ c} and the compliance types to W and Y, with the continuity of the potential outcomes at c; (3) formal axis charts of the boundary bias of the kernel estimator against the local linear estimator as h grows (sliders b and k), and of the variance (6.18) against τ_w on a log axis (sliders τ and ρ, the Figure 3 value 约 0.40 marked). Setting cards: `|a` (SRD jump in Pr(W=1|X) and μ0, μ1), `|a|b` (FRD jump 约 0.36 → 约 0.76, ratio, types), `|a|c` (windows and local linear segments with an h slider; FRD/TSLS chain), `|a|d` (trimming and the variance components), `|a|e` (continuity with the excluded jump), `|a|e|a` (CDFs with the same mean and different spread), `|a|b|a` (monotonicity table).

直觉: 7 kept from the digest; none rewritten. No 解读 card written. After the first write, `check-settings.mjs` found a `first` fault for τ (charts spelled `\rm SRD`); every `\rm X` in the module became `\mathrm{X}` and the cards were written again (5 changed).

Gates (real output, after the rewrite):
- `zt-check --model "imbens2008regression/2|f" --charts`: "8 chart(s) in 28 card(s); 0 lint fault(s); 0 card(s) without a figure; 0 card(s) without a full 直觉".
- `verify.mjs --model "imbens2008regression/2|f"`: "8 chart(s) in 28 card(s); 0 lint fault(s); 0 render failure(s); 0 card(s) without a figure; 0 card(s) without a full 直觉", light and dark PNGs read.
- `qa-box.mjs --key imbens2008regression`: "charts with a fault: 0 / 8".
- `check-settings.mjs "imbens2008regression/2|f"`: "settings: all in the setting part, as a dependency tree".
- Term-link relink under the lock, then `-PlanOnly`: complete true, cards_changed 0, cards_refused 0.

## Claude's explanation cards (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-explain-20261228.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|f` | formal | `2\|f\|c` | 13 | 0 |
| `3\|e` | concept | `3\|e\|b` | 1 | 1 |

17 cards in all. Gate: `explain-model.mjs check` 2 models, 17 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.
