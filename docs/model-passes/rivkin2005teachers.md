# Post-Digest Model Passes Report: `rivkin2005teachers`

- Owner: Xingtong Chen
- Generated: 2026-12-25 11:29 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=False |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=1 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=65, same_true=0, synced_terms=0 / 22 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Escalations / Handoffs (`post_digest_handoff.json`)

- `{"key": "rivkin2005teachers", "stage": "post-import", "model": "rivkin2005teachers/1|d", "reason": "keep prose ref (avoid import cycle)", "detail": "limits card rivkin2005teachers/1|d|c cites 参照 [[rivkin2005teachers/2|b]] for empirical follow-up check on nonrandom attrition bias (2|b|a|5|g). NOT wired as 依赖 because 2|b already imports 1|d|a|2|a and 1|d|a|2|b; wiring 1|d -> 2|b would create an import cycle and invert formal-to-empirical direction."}`
- `{"key": "rivkin2005teachers", "stage": "post-import", "model": "rivkin2005teachers/2|b", "reason": "mixed singleton risk on conversion card", "detail": "conversion card rivkin2005teachers/2|b|a|4|b|a cites [[rivkin2005teachers/1|d]] 式 (7) in prose (not in refers_candidates). Left untouched because imports.mjs isSingletonImport only protects hypothesis->result and calibration->estimate; wiring a conversion card with 依赖 onto 1|d|a|2|a could trigger a mixed-singleton conflict or pull a 整块 closure."}`
- `{"key": "rivkin2005teachers", "stage": "post-import", "model": "rivkin2005teachers/3|b", "reason": "keep prose ref on conversion card (empirical->empirical)", "detail": "conversion card rivkin2005teachers/3|b|a|3|b|a cites [[rivkin2005teachers/2|b]] in prose (not in refers_candidates) for the 1 SD teacher quality lower bound. Left as prose reference (out of hypothesis/data/measurement scope)."}`
- `{"key": "rivkin2005teachers", "stage": "post-import", "model": "rivkin2005teachers/1|d", "reason": "keep prose ref (avoid import cycle)", "detail": "limits card rivkin2005teachers/1|d|c cites 参照 [[rivkin2005teachers/2|b]] for empirical follow-up check on nonrandom attrition bias (2|b|a|5|g). NOT wired as 依赖 because 2|b already imports 1|d|a|2|a and 1|d|a|2|b; wiring 1|d -> 2|b would create an import cycle and invert formal-to-empirical direction."}`
- `{"key": "rivkin2005teachers", "stage": "post-import", "model": "rivkin2005teachers/2|b", "reason": "mixed singleton risk on conversion card", "detail": "conversion card rivkin2005teachers/2|b|a|4|b|a cites [[rivkin2005teachers/1|d]] 式 (7) in prose (not in refers_candidates). Left untouched because imports.mjs isSingletonImport only protects hypothesis->result and calibration->estimate; wiring a conversion card with 依赖 onto 1|d|a|2|a could trigger a mixed-singleton conflict or pull a 整块 closure."}`
- `{"key": "rivkin2005teachers", "stage": "post-import", "model": "rivkin2005teachers/3|b", "reason": "keep prose ref on conversion card (empirical->empirical)", "detail": "conversion card rivkin2005teachers/3|b|a|3|b|a cites [[rivkin2005teachers/2|b]] in prose (not in refers_candidates) for the 1 SD teacher quality lower bound. Left as prose reference (out of hypothesis/data/measurement scope)."}`

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-organize-20261226.sqlite3`. Scratch: `D:\zt-digest\_post\econ40\rivkin2005teachers\`.

**Source divisions** (`book.zh.md`): 摘要与 1 引言, 2 学校与教师, 3 教师效应的识别 (3.1, 3.2, 3.3), 4 得克萨斯州数据库, 5 教师质量方差的下界估计 (5.1, 5.2), 6 教育生产函数估计 (6.1, 6.2 with 6.2.1, 6.2.2), 7 结论, 附录 A, 附录 B, 附录 C.

**Final top line** (Cards per branch): 1 §1 (10) · 2 §2 (41) · 3 §3 (54) · 4 §4 (7) · 5 §5 (76) · 6 §6 (62) · 7 §7 (7) · 8 附录 A (4) · 9 附录 B (5) · 10 附录 C (6) · 11 术语表 (78) · 12 参考文献 (53). 398 Cards before, 404 after: five new heads (§1, §4, §7, 附录 A, 附录 B) and one demote summary (§6.2).

**Crossers.** All five digest groups crossed divisions. Group 1 (§1–§3.1) head became §2; §1 notes and the structure Card to a new head; §3 preamble and §3.1 chain to §3. Group 2 (§3.2–§5.1) head became §3; §4 chain to a new head; §5 preamble and §5.1 chain (they hung in a footnote chain) to §5. Group 3 (§5.2–§6.2) head became §5; §6 preamble, §6.1 and §6.2 chains and the production-function Model Card to §6. Group 4 (§6.2.1–§7) head became §6; §6.2.1 and §6.2.2 chains with their Findings under the §6.2 note; §7 chain to a new head. Group 5 (附录 A–C) head became 附录 C; 附录 A and 附录 B chains to new heads. Findings sit beside the note that reports them.

**Models after the move:** `2|b` empirical, `3|e` formal (value-added model and turnover identification), `5|d` empirical (variance lower bound), `6|d` empirical (education production function). No model Card edited.

**Leads.** `rewrite`: root index, structure Card `1|b`, heads `1`–`10`. `demote`: §6.2 (`6|c`, the Table VII note moved to `6|c|a` with its footnote Card). Corrections a move made false: 20 Finding `来源` lines linked old group Cards, now the tree root; inline Links in `1|a|4` (§5 and §6 now `5` and `6`), `3|b|4` (next section `3|c`), `8|a` (eq. (7) `3|d|2`), `9|a` (data `4`). No source contradictions found.

**Gates.** `check.mjs`: top line as above, "398 Cards before, 404 now", no fault. `zt-check --tree`: no fault. `term-link relink` then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2026-12-26).** Line numbers match the bilingual source of `cited/plan.json`. Retargeted 140 `另见` Links in 52 Cards, kept 0, without a line number 0 (a second plan: changed 0, kept 140). No place line lacked a `另见` Link (addlink plan: 0 lines). Relink: `cards_changed` 0, `complete` true, `cards_refused` 0; `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate (2026-12-26)

- Backup: `D:\zt\backups\zt-before-econ40-illustrate-20261226.sqlite3`.
- Head: `rivkin2005teachers/3|e` (value-added model and the turnover-based identification of within-school teacher-quality variance). Formal Model Card.
- Module: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\rivkin2005teachers-3_e.mjs`.
- Figures: 6 (Model Card in three parts: order of estimation (2)→(3)→(4)→(5)→(7)→regression; structure of the differences and threats; identification line of (7) (示意) and the Appendix A attrition bias computed exactly from Table A1, estimate 0.25 + s/2 with Table A2 (0.5) and Table A3 (0.75) marked; settings `|a`, `|a|b`, assumptions `|a|b|a`, `|a|b|b`, `|a|b|c`).
- 直觉: `|a|b|b` rewritten (the old 怎样进入模型 stated the result of chapter 2); the others kept. The notation card `|a|a` rows for $e_s$, $E$, $\sigma_{\theta_s}^2$, $\sigma_{\theta_s^c\theta_s^{c'}}$ now point to `|a|c`, where a reader first meets them (check-settings `first`).
- Gates: `zt-check --model rivkin2005teachers/3|e --charts` 0 lint faults, 0 Cards without a figure, 0 without a full 直觉; `verify.mjs --model` 0 lint faults, 0 render failures; `qa-box.mjs --key rivkin2005teachers` 0/6 charts faulty; term-link relink and `-PlanOnly`: complete true, cards_changed 0, cards_refused 0; `check-settings.mjs`: all in the setting part, as a dependency tree. A rerun of the module prints `same` for every Card.
