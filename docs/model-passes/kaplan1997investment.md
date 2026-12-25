# Post-Digest Model Passes Report: `kaplan1997investment`

- Owner: Xingtong Chen
- Generated: 2026-12-25 11:29 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=False |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=1 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=10, same_true=0, synced_terms=0 / 26 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Escalations / Handoffs (`post_digest_handoff.json`)

- `{"key": "kaplan1997investment", "stage": "post-import", "model": "kaplan1997investment/4|b", "reason": "refers_candidate_empirical_to_empirical", "detail": "kaplan1997investment/4|b|a|1 has `参照 [[kaplan1997investment/3|b]]：本假说来自它的预测。`, but 3|b is an empirical model (not a formal theory model). 4|b tests the Q measurement-error alternative explanation for 3|b's reverse-ordering finding; wiring 依赖 to an estimate card (e.g., 3|b|a|5|b) is not protected by imports.mjs isSingletonImport and would upgrade to 整块, pulling 3|b's empirical closure (and transitively 1|d) into 4|b. Left as 参照 for human/coordinator review (optionally clarify prose note)."}`
- `{"key": "kaplan1997investment", "stage": "post-import", "model": "kaplan1997investment/5|b", "reason": "refers_candidate_empirical_to_empirical", "detail": "kaplan1997investment/5|b|a|1 has `参照 [[kaplan1997investment/3|b]]：本假说来自它的预测。`, but 3|b is an empirical model (not a formal theory model). 5|b tests the financial-distress alternative explanation for the constrained firms in 3|b's sample; wiring 依赖 to 3|b parts is not protected by imports.mjs isSingletonImport and would expand into 整块 empirical closure. Left as 参照 for human/coordinator review (optionally clarify prose note)."}`
- `{"key": "kaplan1997investment", "stage": "post-import", "model": "kaplan1997investment/4|b", "reason": "refers_candidate_empirical_to_empirical", "detail": "kaplan1997investment/4|b|a|1 has `参照 [[kaplan1997investment/3|b]]：本假说来自它的预测。`, but 3|b is an empirical model (not a formal theory model). 4|b tests the Q measurement-error alternative explanation for 3|b's reverse-ordering finding; wiring 依赖 to an estimate card (e.g., 3|b|a|5|b) is not protected by imports.mjs isSingletonImport and would upgrade to 整块, pulling 3|b's empirical closure (and transitively 1|d) into 4|b. Left as 参照 for human/coordinator review (optionally clarify prose note)."}`
- `{"key": "kaplan1997investment", "stage": "post-import", "model": "kaplan1997investment/5|b", "reason": "refers_candidate_empirical_to_empirical", "detail": "kaplan1997investment/5|b|a|1 has `参照 [[kaplan1997investment/3|b]]：本假说来自它的预测。`, but 3|b is an empirical model (not a formal theory model). 5|b tests the financial-distress alternative explanation for the constrained firms in 3|b's sample; wiring 依赖 to 3|b parts is not protected by imports.mjs isSingletonImport and would expand into 整块 empirical closure. Left as 参照 for human/coordinator review (optionally clarify prose note)."}`
