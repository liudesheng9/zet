# Post-Digest Model Passes Report: `akcigit2010growth`

- Owner: Xingtong Chen
- Generated: 2026-11-29 15:22 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `escalate` | reasons=['structural_fault'] |
| Step 7b Stage 4 Import | `skipped_escalated` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `skipped_escalated` | pairs=0, same_true=0, synced_terms=0 / 0 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Escalations / Handoffs (`post_digest_handoff.json`)

- `{"key": "akcigit2010growth", "stage": "post-triage", "route": "escalate", "reasons": ["structural_fault"], "fold_groups": [], "hygiene_heads": [], "escalated_heads": ["akcigit2010growth/4|b"], "faults": {"akcigit2010growth/4|b": ["inside", "inside"]}, "premises_advisory": {"akcigit2010growth/4|b": 28, "akcigit2010growth/16|b": 21}, "canonical_provenance": {"model_map_option": true, "allocated_json": true}, "skipped_concept_heads": []}`
- `{"key": "akcigit2010growth", "stage": "post-triage", "route": "escalate", "reasons": ["structural_fault"], "fold_groups": [], "hygiene_heads": [], "escalated_heads": ["akcigit2010growth/4|b"], "faults": {"akcigit2010growth/4|b": ["inside", "inside"]}, "premises_advisory": {"akcigit2010growth/4|b": 28, "akcigit2010growth/16|b": 21}, "canonical_provenance": {"model_map_option": true, "allocated_json": true}, "skipped_concept_heads": []}`

## Post-digest Stage 1: literature organize (2026-11-29)

Live box `D:\zt`, writes serialized under the batch write lock. Prerequisite: `get_terms akcigit2010growth` coverage missing 0 (34 rows, 34 published); the run-report gap `termcards plan_stale` is understood (Term Cards published afterwards). Backup: `D:\zt\backups\zt-before-iof17-organize-2026-11-29.sqlite3` (batch backup). Scratch: `D:\zt-digest\_post\akcigit2010growth`.

Source divisions (NBER w16443, `book.zh.md` headings): front matter (cover, abstract); §1 引言 with the unnumbered 经验基础; §2 理论框架 (2.1–2.8, with 2.4.1–2.4.4, 2.6.1–2.6.2, 2.7.1–2.7.3, 2.8.1–2.8.5); §3 创新的实证研究 (3.1–3.6, with 3.5.1–3.5.4); §4 结论; §5 理论附录; 实证附录 (its sections mirror §3.1–§3.6, then 附表 1a–7).

Final top line:

```
1  封面与摘要 (unchanged)
2  1 引言 (rewrite): 2|a 引言正文 · 2|b 经验基础 (old 3)
3  2 理论框架 (old 4, rewrite): 3|a 2.1 · 3|b formal Model Card (old 4|b) · 3|c 2.2 · 3|d 2.3 · 3|e 2.4 (old 5, rewrite; 2.4.1–2.4.4 = 3|e|b..e, old 6–8)
   · 3|f 2.5 (old 9) · 3|g 2.6 (old 10, rewrite; 2.6.1 3|g|a, 2.6.2 3|g|b = old 11) · 3|h 2.7 (old 12, rewrite; 2.7.1–2.7.3 = 3|h|b..d, old 13–14)
   · 3|i 2.8 (old 15, rewrite; 2.8.1 3|i|a, 2.8.2–3 3|i|b, 2.8.4–5 3|i|c)
4  3 创新的实证研究 (old 16, rewrite): 4|a 3.1 · 4|b empirical Model Card (old 16|b) · 4|c 3.2 · 4|d 3.3 (old 17, rewrite) · 4|e 3.4 (old 18)
   · 4|f 3.5 (old 19, rewrite; 3.5.1 4|f|d = old 20, 3.5.2 4|f|e, 3.5.3 4|f|f = old 21 rewrite, 3.5.4 4|f|g = old 22) · 4|g 3.6 (old 23)
5  4 结论 (old 24|a, retitled)
6  5 理论附录 (old 24, rewrite)
7  实证附录 (new summary, demote of old 25): 7|a 数据构建 (old 25, rewritten; LBD, RAD, NBER 专利数据库) · 7|b 规模与增长率 · 7|c 规模与创新强度 (old 26)
   · 7|d 专利引用 · 7|e 创新类型与企业规模分布 (old 27, rewrite; 探索/利用, 质量, 完整的质量分布, 动态效应) · 7|f 创新类型与企业增长率 (old 28, rewrite; 附表 at its end)
8  术语表 (Term list) · 9 参考文献 (Cited list)
```

Crossers and how each was settled:
- old 3 经验基础 (unnumbered, between §1 and §2): nested as a Side branch of §1 (judgement: it is unnumbered and opens with "before the model", so read as part of §1).
- old 4 (§2–§2.3 in one chain): split into 2.1 / 2.2 / 2.3 branches; old 4 rewritten as the §2 summary (its text summarized only 2.1–2.3).
- old 12|a chain (§2.7 + §2.7.1): 2.7.1 cards moved to their own branch.
- old 15 (§2.7.3 lemma 2 + §2.8–2.8.1): lemma 2 card moved to the end of 2.7.3; old 15 became the 2.8 head.
- old 16 (§2.8.2–2.8.5 + §3 + §3.1 + empirical model): the 2.8 cards moved to 2.8; old 16 (tie, later division) became the §3 head; the empirical Model Card stays in §3 after 3.1 (judgement: it cites s03, but its body is the §3 test).
- old 17 (§3.2 + §3.3): §3.2 card moved out; old 17 became the 3.3 head (title and body corrected).
- old 21 (§3.5.2 + §3.5.3): §3.5.2 card with its Finding moved out; old 21 became the 3.5.3 head (corrected).
- old 24 (§4 + §5): §4 cards made a top Card; old 24 kept §5 (retitled).
- old 25–28 (empirical appendix, four groups across nine source sections): regrouped by the appendix sections, which mirror §3.1–§3.6; NBER 专利数据库 filed under 数据构建 (judgement: §3.1 covers all three sources; the OCR heading level differs); 完整的质量分布 and 动态效应 filed under 创新类型与企业规模分布, as §3.5.3–§3.5.4 are in the main text (judgement); 附表 1a–2 left at the end of the last section.
- Whole units: both Model Cards moved whole (72 and 76 Cards).

Summary leads: rewrite 2, 3, 3|e, 3|g, 3|h, 3|i, 4, 4|f, 7|a, 7|e (appendix 3.5 mirror); demote 7 (new appendix summary). Corrected heads without subdivisions: 4|d, 4|f|f, 6, 7|c, 7|f, title of 5. Root index rewritten to the new top line.

Gate: `scripts/check.mjs` top line follows the source; Term list then Cited list at the tail; Card count 465 → 466 (the new appendix summary); no whole unit changed size; `list_broken_links` empty. `term-link -Step relink`: cards_changed 0, complete true, cards_refused 0; `-PlanOnly`: cards_changed 0, complete true, cards_refused 0.

## Post-digest Stage 2: illustrate (2026-11-29)

Backup: `D:\zt\backups\zt-before-akcigit2010growth-illustrate-2026-11-29.sqlite3` (integrity ok).

Model Cards: `akcigit2010growth/3|b` formal (the head escalated as old `4|b`); `akcigit2010growth/4|b` empirical (no Stage 2).

`3|b` illustrated with module `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\akcigit2010growth-3_b.mjs`: Model Card figure in three parts (参与者与求解顺序, 因果结构, 变化与传导) and one figure in each of the 10 setting/assumption cards (|a, |a|b, |a|c, |a|c|b, |a|c|c, |a|c|d, |a|d, |a|d|a, |a|i, |a|j). The digest's **直觉** sections were right and kept. The existing chart in 例示 card |a|c|a kept.

Results: `zt-check --model akcigit2010growth/3|b --charts`: 12 charts, 0 lint faults, 0 cards without a figure, 0 without a full 直觉. `verify.mjs --model`: 0 lint, 0 render failures, light and dark PNGs inspected (three label overlaps fixed and re-verified). `zt-check --model --skip-shared`: faults 0. check-model `--stage final` pass; check-network clean; check-premises 28 hits, all in chapter cards and |a|h, the same count as the swarm's premises advisory (none from the figures). A rerun of apply.mjs prints `same` for all 11 Cards.

Open (not fixed, escalated): check-settings still reports `inside` for |a|c|a and |a|j|a (例示 cards in the setting part) and `balance` for |a and |a|h; these faults predate this pass and do not block the chart gates.

Final `term-link -Step relink` and `-PlanOnly`: cards_changed 0, complete true, cards_refused 0. `list_broken_links` empty.

## Claude's explanation cards (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ-all-explain-20261219.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `3\|b` | formal | `3\|b\|c` | 24 | 8 |
| `4\|b` | empirical | `4\|b\|c` | 4 | 10 |

48 cards in all. Gate: `explain-model.mjs check` 2 models, 48 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `4|b|a|10|a`: value, standard error and N were those of the full sample. Now 1.202 (0.087), N = 235,968 (Appendix Table 4a, 1000+ group).
- **Corrected:** `4|b|a|10|b`: same error. Now 1.786 (0.202), N = 40,026 (Appendix Table 4b, lowest quartile).
- **The paper's own statement, note added:** `3|b|a|d`: the paper writes the present value of wages as w/r in (8). Wages grow at g on the balanced growth path, so it should be w/(r - g).
- **Left as it is:** `4|b|a|9|h`: the check does test both assumptions 1 and 2 (matching and the RAD threshold). Only the Link to assumption 2 is absent, so no number is wrong.
