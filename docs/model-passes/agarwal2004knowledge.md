# Post-Digest Model Passes Report: `agarwal2004knowledge`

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

Live box (`D:\zt`, owner request, batch of 17 IOF papers; every write ran under the shared batch write lock). Backup: `D:\zt\backups\zt-before-iof17-organize-2026-11-29.sqlite3` (batch-wide, taken before Stage 1). Prerequisite: `get_terms agarwal2004knowledge` shows `coverage.missing 0` (31 rows, 31 published), so the run report's `termcards ... plan_stale` gap is understood. Scratch: `D:\zt-digest\_post\agarwal2004knowledge`.

### Source divisions

From the bilingual source (`scholar-archive/files/2816/...zh-bilingual.md`, English all-caps headings mark the top level): untitled introduction (abstract and §1), `KNOWLEDGE INHERITANCE THROUGH EMPLOYEE ENTREPRENEURSHIP` (untitled opening, then `Incumbent Knowledge and Spin-out Generation`, `Inherited Knowledge as a Source of Spin-out Knowledge`, `Spin-out Knowledge Capabilities and Survival`), `METHODS` (`Context`, `Pace of Technological Change`, `Types of Entrants`, `Construct Measurement`, `Estimation`), `RESULTS`, `DISCUSSION` (`Theoretical Contributions`, `Limitations and Future Research`), `CONCLUSION`, `REFERENCES`. The Chinese `book.zh.md` flattens these levels; the English capitals decide.

### Final tree (top line, 8 Cards, 274 Cards in the tree, unchanged)

```
1  导论 (8)                      1 head (abstract, §1) · 1|a..1|a|1 §1 notes · 1|b concept model · 1|c structure Card
2  通过雇员创业实现的知识继承 (12, rewrite)   2|c §2 opening · 2|d..2|d|2 在位企业知识与衍生企业生成 · 2|e 继承知识 (rewrite) + 2|e|a · 2|f..2|f|4 知识能力与生存
3  方法 (67, rewrite)            3|a 情境 · 3|b empirical model (whole) · 3|c 技术变化速度 (+ event 3|c|a) · 3|d 进入者类型 (rewrite) + 3|d|a..d · 3|e..3|e|4 构念测量 · 3|f 估计 + 3|f|a..a|1
4  结果 (18)                     unchanged
5  讨论 (15, rewrite)            5|a..5|a|3 discussion text · 5|b, 5|c Findings · 5|d 理论贡献 (+5|d|a..a|2) · 5|e 局限与未来研究 (rewrite) + 5|e|a..a|1
6  结论 (1)                      old 9|a|2
7  术语表 (32)
8  参考文献 (120)
```

### Moves, crossers, and leads

- Three `batch.mjs --commit` batches, tail to head, each with 0 breaks and 0 refusals: `A_discussion.ops` (conclusion `9|a|2` → top `8`; `8` and `9` → Side branches of `7`), `B_methods.ops` (`3|a|1`, `4`, `4|a|1..4|a|5`, `5` → Side branches of `3`), `C_intro_theory.ops` (`1|c` before `1` as the intro head; `1|c|1..2`, `1|d`, `1|e` under it; `1|c|4..6`, `2`, `2|a|1..5` → Side branches of old `1`).
- Crossers: old top `1` (intro + theory) went to the theory division, which holds most of its text (three streams, two knowledge types, H1), and became the theory summary; the intro head is the abstract Card. Old top `2` (H2 + H3/H4 group summary) became the head of `继承知识作为衍生企业知识的来源`, rewritten to H2 only (H3/H4 are carried by `2|f..` and the theory summary). Old top `3` (context + pace) became the Methods summary; `3|a|1` (pace) split off as its own subdivision. Old top `4` (types + measurement) became the head of `进入者类型`, rewritten to that subdivision; the measurement chain split off. Old top `5` (estimation group summary) stays as the head of `估计` (summary followed by detail Cards). Old top `9` (limitations + conclusion) became the head of `局限与未来研究`, rewritten; the conclusion Card `9|a|2` became the top `结论`. Old top `8` stays as the head of `理论贡献`.
- Whole units: concept model `1|d` → `1|b` (3 parts, intact); empirical model `3|b` (48 parts) did not move. It stays as a Side branch of the Methods summary, right after `情境`, where its data panel starts.
- Summary leads (`leads.mjs --commit`, mode rewrite): `2`, `2|e`, `3`, `3|d`, `5`, `5|e`. Hand edits (locked `zt-digest call`): root index rewritten to the 6 source divisions; structure Card `1|c` argument section rewritten for the new top line; `5|d` position line corrected (no more "第 7/9 组") and a missing source line added (`I3`, pre-existing); `3|f` position line corrected.

### Gate result

- `scripts/check.mjs` and `zt-check --tree agarwal2004knowledge`: `no fault`. Top line follows the source's top divisions; `术语表` then `参考文献` last; no crosser left.
- `list_broken_links` (agent): empty.
- `zt-check --cards` on the 10 written Cards: `faults: 0` (advisory L1/L2/I4 only).
- `zt-digest term-link -Step relink -CitationKey agarwal2004knowledge`, then `-PlanOnly`: `cards_changed 0`, `complete true`, `cards_refused 0`.

## Post-digest Stage 2: illustrate (2026-11-29)

N/A — no formal models. The tree has two Model Cards: `agarwal2004knowledge/1|b` (`level: concept`, read with `get_model`) and `agarwal2004knowledge/3|b` (`level: empirical`). No illustrate backup was taken, because Stage 2 wrote nothing.

## Final term-link convergence (2026-11-29)

`zt-digest term-link -Step relink -CitationKey agarwal2004knowledge -PlanOnly`: `ok true`, `complete true`, `cards_changed 0`, `links_added 0`, `cards_refused 0`.

## Claude's explanation cards (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ-all-explain-20261219.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `1\|b` | concept | `1\|b\|b` | 0 | 1 |
| `3\|b` | empirical | `3\|b\|d` | 1 | 6 |

10 cards in all. Gate: `explain-model.mjs check` 2 models, 10 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `3|b|a|7|b`, `3|b|a|7`, `3|b`: the survival coefficient 0.70 was called significant against all other entrants. It is significant only against the omitted group (non-spin-out start-ups); differences from the two other types are not tested (Table 5).
- **The paper's own statement, note added:** `3|b|a|4|e`: with the coefficients of Table 2, model 2, the index is 3.47 with both kinds of knowledge and 3.72 or 3.59 with one. The gap is well within the error, so the data do not show clearly fewer spin-outs when both are high.
- **Corrected:** `3|b|a|8|c`: the numbers 2 and 3 meant the paper's hypotheses H2 and H3, not the identification assumptions. The card now says so.
