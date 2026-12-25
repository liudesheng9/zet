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
