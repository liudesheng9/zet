# Post-Digest Model Passes Report: `bernstein2015going`

- Owner: Xingtong Chen
- Generated: 2026-11-29 15:22 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `clean` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 12 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-11-29)

Live box `D:\zt`. Every write ran under the shared batch lock (`zt-write-lock.mjs`). Scripts were run from `E:\zet\skills\zt-literature-organize\scripts`. Scratch: `D:\zt-digest\_post\bernstein2015going`.

- Backup: the batch-wide Stage 1 backup `D:\zt\backups\zt-before-iof17-organize-2026-11-29.sqlite3` (no separate backup for this paper).
- Prerequisites: tree not locked; `get_terms bernstein2015going` shows 28 rows, 28 published, `coverage.missing` 0, 0 faults.
- Source divisions (`D:\zt-digest\bernstein2015going\book.zh.md`): 摘要 (with the untitled introduction); I 数据 (A, B with B.1–B.2, C); II 实证策略 (A, B, C); III 实证结果 (A with A.1–A.3, B with B.1–B.2, C); IV 潜在影响渠道 (opening, A with A.1–A.4, B with B.1–B.3, C 讨论); V 结论; 附录; 支持信息.

Final top line:

```
1  摘要与引言 (unchanged)                 1|c introduction chain · 1|d structure Card
2  I. 数据 (rewrite)                     2|a I.A · 2|b I.B (B.1, B.2 as a chain; finding 2|b|2|b) · 2|c I.C (findings 2|c|1|a, 2|c|2|a)
3  II. 实证策略 (rewrite)                 3|a II.A (finding 3|a|2|b) · 3|b empirical Model Card (whole, unchanged) · 3|c II.B (finding 3|c|1|a) · 3|d II.C
4  III. 实证结果 (rewrite)                4|a III.A (A.1–A.3 as a chain; findings 4|a|a, 4|a|1|a, 4|a|2|a, 4|a|3|a) · 4|b III.B · 4|c III.C
5  IV. 潜在影响渠道 (rewrite)             5|a §IV opening · 5|b IV.A (A.1–A.4) · 5|c concept Model Card (whole) · 5|d IV.B (findings 5|d|1|b, 5|d|1|c, 5|d|2|a) · 5|e IV.C (old 6|a, 6|a|1)
6  V. 结论 (old 6, rewrite)               6|a §V text (old 6|a|2)
7  附录 (rewrite)                        7|a Panel A · 7|a|1 Panels B–C
8  支持信息 (old 7|a|2, moved to the top line)
9  术语表 (Term list, 29 Cards)
10 参考文献 (Cited list, 67 Cards)
```

Moves: one batch `01-all.ops` (27 items; preview complete true, refusals [], breaks 0, 669 Link macros rewritten, 148 Cards renamed; committed). The digest had filed each section's subsections as one Direct chain under the section lead; each first-level subsection (A, B, C) became its own Side branch of the section lead, and each Finding Card moved under the subsection Card that states the same result.

Crossers and how each was settled:
- Old top Card 6 held §IV.C (6|a, 6|a|1) and §V (6|a|2). The §IV.C chain moved into §IV as subsection C (`5|e`). Old 6 stayed on the top line as the §V head and was rewritten for §V only. Judgement call: by the majority rule old 6 (whose text was mostly §IV.C) would have gone to §IV.C, with `6|a|2` as the top Card of §V. It stayed as the §V head because the root index, the introduction Card 1, the structure Card 1|d and the appendix lead already link it as the conclusion.
- Old top Card 7 held the appendix and the supporting information. 支持信息 is a top division in the source, so old `7|a|2` moved to the top line as `8`; 7 was rewritten for the appendix only.

Summary leads (`leads.json`, all `rewrite`, no demote: each section head already spoke for its whole section): 2, 3, 4, 5, 6, 7 got the source's division name in the title, a summary, `小节索引：` with Links to the subsection heads, `在全书中的位置：` and the source line. Their earlier relation lines (对应 …) were kept. The root index was rewritten to list the new top line (10 Cards; edited with `edit_card` body only, because `leads.mjs` refuses a title on the Literature Card). The structure Card 1|d got corrected lines for §IV (IV.C) and §V, and a line for 支持信息.

Calls that could go the other way: second-level subsections (I.B.1–B.2, III.A.1–A.3, III.B.1–B.2, IV.A.1–A.4, IV.B.1–B.3) stay as Direct chains inside their first-level subsection, with no summary lead of their own; the empirical Model Card `3|b` (§I–§IV, appendix) stays whole under §II, where its design starts; old 6 kept as the §V head (see above).

Gate: `scripts/check.mjs` no fault; the top line follows the paper's top divisions; 术语表 then 参考文献 at the tail; no crosser left; `list_broken_links` empty. Term relink: `zt-digest term-link -Step relink -CitationKey bernstein2015going` gave cards_changed 0, complete true, cards_refused 0; `-PlanOnly` gave cards_changed 0, complete true, cards_refused 0.

## Post-digest Stage 2: illustrate (2026-11-29)

N/A — no formal models. `get_model` levels: `bernstein2015going/3|b` empirical, `bernstein2015going/5|c` concept. No Stage 2 backup was taken, because nothing was written.

Final `term-link -PlanOnly`: cards_changed 0, complete true, cards_refused 0.

## Claude's explanation cards (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ-all-explain-20261219.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `3\|b` | empirical | `3\|b\|d` | 1 | 9 |
| `5\|c` | concept | `5\|c\|b` | 0 | 1 |

13 cards in all. Gate: `explain-model.mjs check` 2 models, 13 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **The paper's own statement, note added:** `3|b|a|8|d`, `4|b|3`: Table IX marks 0.095 (0.048) with three stars. The ratio is 1.98, so it reaches 5% only.
