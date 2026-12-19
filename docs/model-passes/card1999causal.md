# Post-Digest Model Passes Report: `card1999causal`

- Owner: Xingtong Chen
- Generated: 2026-12-19 22:07 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=4 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=14, same_true=0, synced_terms=0 / 14 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-19)

Owner: Xingtong Chen

Live box. Every write ran under the shared write lock (`lockrun.mjs`). No subagents, no DeepSeek calls.

Backup: `D:\zt\backups\zt-before-econ10-organize-20261219b.sqlite3`.

### Source divisions

目录与摘要; 1 导论与概述; 2 人力资本收入函数 (opening, 2.1–2.4); 3 教育回报的因果建模 (3.1–3.8); 4 近期实证研究的选择性综述 (opening, 4.1–4.4); 5 结论; 附录 A (A.1–A.3); 参考文献.

### Final top line

| Card | Division | Own Cards |
|---|---|---|
| 1 | 1. 导论与概述 (摘要 inside; structure Card `1\|g`) | 5 |
| 2 | 2. 人力资本收入函数 | 56 |
| 3 | 3. 教育回报的因果建模 | 94 |
| 4 | 4. 近期实证研究的选择性综述 | 63 |
| 5 | 5. 结论 | 7 |
| 6 | 附录 A | 4 |
| 7 | 术语表 | 100 |
| 8 | 参考文献 | 90 |

Model Cards: `2|b` formal (Mincer, 18 Cards), `2|c` empirical (CPS, 28), `3|a` formal (Becker–Card, 55), `3|g|b` empirical (表 2, 19), `4|f|a` empirical (1940 census, 14), `4|g|a` empirical (表 5, 21).

### Crossers

- Old group 1 held 摘要, §1 and §2. §2 became top Card 2. Its chain was split into the opening and 2.1–2.4.
- Old group 4 held §5 and appendix A. The A.1–A.3 notes became top Card 6. The proofs inside model `3|a` stay with the model, because a model is kept whole where it starts.
- The single chains of §3 and §4 were split into subsection branches 3.1–3.8 and 4.1–4.4.
- Findings moved beside the note that reports them: `2|d|a|a`, `3|b|a`–`3|b|c`, `4|f|1|b|a`, `4|f|1|b|b`.

### Leads and text

- `rewrite`: 1, 3, 4, 5. `demote`: 2 (the old head is the §2 opening, now `2|a`) and 6 (the old head is A.1, now `6|a`).
- The root index and the structure Card were rewritten. 19 subsection heads got the source's numbers in their titles.
- The source line of finding `2|d|a|a` named the lead of §1. It now names the lead of §2.
- Source corrections: none. A check of every number in the notes against the source found no error.

### Gates

- `check.mjs`: `418 Cards before, 420 now` (the two demotes). No other difference.
- `zt-check --tree card1999causal`: `no fault`. Some tries first ended with `incomplete checker inputs: changing read view`, because sibling sessions wrote to the box during the read.
- `term-link -Step relink`, then `-PlanOnly`: `cards_changed 0`, `complete true`, `cards_refused 0`.

## Post-digest Stage 2: illustrate (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ10-illustrate-20261219.sqlite3`.

| Model | Module (`zt-model-illustrate/modules/`) | Figures | 直觉 |
|---|---|---|---|
| `2\|b` Mincer (18 Cards) | `card1999causal-2_b.mjs` | 5: Model Card, `a`, `a\|c`, `a\|d`, `a\|f` | 5 already complete, kept |
| `3\|a` Becker–Card (55 Cards) | `card1999causal-3_a.mjs` | 12: Model Card, `a`, `a\|b`, `a\|d` to `a\|l` | 11 already complete, kept |

### Numbers in the axis charts

- `2|b`: the schooling slopes 0.100 (hourly) and 0.142 (annual) are table 1, men. The chapter gives no experience coefficients. The experience curves use c = 0.06 and d = -0.001, and the caption says 示意.
- `3|a`: k1 = k2 = 0.003 and the intercepts are approximate readings of the paper's figure 4. The paper's own numbers are R0 = 0.9, rho = 0.75 and 0.55, pi_F = 0.4 and rho_SF^2 = 0.3. The cross-section chart assumes psi_0 = k1/2, and the family chart assumes lambda_1 tilde = 0.01. The caption states both as 示意.
- The IV chart splits people into three cost groups with returns 0.055, 0.060 and 0.065. These follow from the figure 4 readings. The equal group shares are illustrative.

### Gates

- `zt-check --model <head> --charts`: `2|b` 5 charts in 18 Cards, `3|a` 12 charts in 55 Cards. Both: 0 lint faults, 0 Cards without a figure, 0 without a full 直觉.
- `verify.mjs --model <head>`: 0 render failures for both.
- `qa-box.mjs --key card1999causal`: 0 of 17 charts with a fault.
- `term-link -Step relink`, then `-PlanOnly`: `cards_changed 0`, `complete true`, `cards_refused 0`.
- `zt-check --tree card1999causal`: `no fault`.
