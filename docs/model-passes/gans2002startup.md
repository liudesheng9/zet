# Post-Digest Model Passes Report: `gans2002startup`

- Owner: Xingtong Chen
- Generated: 2026-11-29 15:22 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=1 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 9 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-11-29)

- Backup: batch backup `D:\zt\backups\zt-before-iof17-organize-2026-11-29.sqlite3` (taken by the coordinator; no separate Stage 1 backup).
- Prerequisite: `get_terms gans2002startup` coverage.missing 0 (19 rows, 19 published); the run report's `termcards plan_stale` gap is understood (Term Cards published afterwards).
- Source divisions (book.zh.md headings, no subsections): title and abstract, 1. 引言, 2. 初创企业商业化战略的决定因素, 3. 数据, 4. 实证结果, 5. 讨论与结论, 附录.
- New top line: `1` 文章信息与摘要, `2` 1. 引言, `3` 2. 决定因素 (formal model `3|b`), `4` 3. 数据 (empirical model `4|b`), `5` 4. 实证结果, `6` 5. 讨论与结论, `7` 附录, `8` 术语表, `9` 参考文献.
- Crossers and how each was settled:
  - Old `1` (one summary of abstract + §1): the abstract card `1|c` moved before it to its own top Card `1`; the structure card `1|d` moved to `1|a` under the abstract; the §1 Direct chain (`2|c` to `2|c|4`) stays under the §1 head `2`.
  - Old `5` (one group of §5 + 附录): the appendix cards (`5|a|2` to `5|a|4`) moved out; `5|a|2` became top Card `7` (附录) with `7|a`, `7|a|1` as its Side chain; `6` keeps §5 only.
  - Empirical model `5|b` (source starts at sections/s03.md:1-60, i.e. §3): moved whole to §3 as `4|b` (after `4|a`, before the §3 findings), by the rule that a whole unit is filed where it starts.
  - Formal model `3|b` (sources s02 and the appendix): stays whole in §2, where it starts.
- Leads (no division has subdivisions, so no summary/demote; texts made false by the moves were rewritten): `2` (§1, abstract removed, retitled "1. 引言：…"), `3` (§2, retitled, appendix link to `7`), `6` (§5 only, retitled "5. 讨论与结论：…"), root index (one line per source division), structure card `1|a` (abstract and 附录 entries added).
- Gate: `scripts/check.mjs` no fault; `zt-check --tree gans2002startup` no fault; `list_broken_links` empty; Term list then Cited list at the tail.
- Relink: `term-link -Step relink` then `-PlanOnly`: cards_changed 0, complete true, cards_refused 0.

## Post-digest Stage 2: illustrate (2026-11-29)

- Backup: `D:\zt\backups\zt-before-gans2002startup-illustrate-2026-11-29.sqlite3` (integrity ok).
- Formal heads: `gans2002startup/3|b` (the only formal model; `4|b` is empirical and takes no Stage 2).
- Module: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\gans2002startup-3_b.mjs`. Figures written: Model Card `3|b` (three parts: game, causal structure, comparative statics in θ, Δ, c, K), setting `3|b|a` (game tree of the two paths), assumption `3|b|a|b` (zero-sum transfer Δ, mature prototype, one imitation), assumption `3|b|a|c` (enforcement before bargaining; one θ on [0,1] for both paths). The digest's **直觉** sections were full and right and were kept.
- `zt-check --model gans2002startup/3|b --charts`: 4 charts, 0 lint faults, 0 cards without a figure, 0 without a full 直觉.
- `verify.mjs --model gans2002startup/3|b`: 0 lint faults, 0 render failures, light and dark PNGs (and per-part PNGs) inspected; rerun of `apply.mjs` prints `same` for every Card.
- Step-4 checks: check-settings `all in the setting part` (output identical before and after the write); check-model final pass, self_sufficient true; check-network clean; check-premises reports 3 pointer hits in the chapter head `3|b|a|1` (its result index names (A2)/(A3)); these existed before this pass and are pointers, not uses. `zt-check --model … --skip-shared`: faults 0 (two R20 advisories on 本章结果 headings).
- Final `term-link -PlanOnly`: cards_changed 0, complete true, cards_refused 0; `list_broken_links` empty.

## Claude's explanation cards (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ-all-explain-20261219.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `3\|b` | formal | `3\|b\|c` | 4 | 2 |
| `4\|b` | empirical | `4\|b\|d` | 2 | 7 |

17 cards in all. Gate: `explain-model.mjs check` 2 models, 17 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.
