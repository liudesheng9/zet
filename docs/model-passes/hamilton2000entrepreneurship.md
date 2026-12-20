# Post-Digest Model Passes Report: `hamilton2000entrepreneurship`

- Owner: Xingtong Chen
- Generated: 2026-11-29 15:22 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=1 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 7 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-11-29)

- Prerequisite: `get_terms hamilton2000entrepreneurship` shows `coverage.missing == 0` (16 rows, 16 published, 0 faults). The run-report gap `termcards ... plan_stale` is understood: the Term Cards were published after the run.
- Backup: `D:\zt\backups\zt-before-iof17-organize-2026-11-29.sqlite3` (batch backup, taken before Stage 1).
- Source divisions (JPE 2000 article): title and abstract; I. Introduction; II. Theoretical Predictions; III. Data and Measurement Issues (A. Measuring Self-Employment Income); IV. Earnings Profiles (A. Implications for Theoretical Models); V. Can Self-Selection Explain the Earnings Differential?; VI. Other Considerations; VII. Conclusion; Appendix (sample construction). The roman sections are the top line; each A subsection nests under its section.
- Top line after the pass: `1` 标题与摘要 · `2` I. 引言 · `3` II. 理论预测 · `4` III. 数据与衡量问题 (III.A at `4|h`) · `5` IV. 收入曲线 (IV.A at `5|k`) · `6` V. 自选择 · `7` VI. 其他考虑 · `8` VII. 结论 · `9` 附录 · `10` 术语表 · `11` 参考文献.
- Crossers and how each was settled (one batch, 10 moves, 184 Cards renamed, 0 broken Links):
  - Old top `1` held the abstract (`1|c`) and §I. The abstract Card became its own top Card `1` (front matter with content), with the digest's structure Card as its Side branch (`1|a`); the §I chain moved under the intro lead (now `2`, chain `2|e`…`2|e|3`).
  - Old top `4` (group "第 4 组", §III.A) was a top Card of its own; it moved to a Side branch of §III (`4|h`) with its findings. Its findings labelled `§IV.A` (`4|h|b`–`4|h|j`) report Table 2/3 and footnote 14 content of §III.A, so they stay in III.A.
  - Old top `6` mixed §IV.A and §V: the §IV.A Card (`6|a`, now `5|k`) with its footnote Card and the two findings labelled `§V.A` (industry estimates and NLSYM independence, which belong to the §IV.A footnotes 22–23; now `5|k|b`, `5|k|c`) moved under §IV; the §V chain stayed under `6`.
  - Old top `7` mixed §VI, §VII and the Appendix: the §VII chain (`7|a|1`–`7|a|3`) became top `8` with its Side chain `8|a`, `8|a|1`; the Appendix Card became top `9`; `7` keeps §VI (`7|a`, `7|b`–`7|e`).
  - The empirical Model Card `4|b` (spans §I, §III–§VII) stays whole where it starts (§III data). The formal Model Card `3|b` stays whole in §II.
- Summary leads (all `rewrite`, `leads.mjs --commit`): `4` (III with III.A) and `5` (IV with IV.A) rewritten as summaries with 小节索引 and position lines; `2`, `4|h`, `6`, `7` rewritten because the moves made their old text false (they covered the abstract, §IV.A, or §VII/Appendix). `3` retitled "II. 理论预测：…". Root index rewritten to the new top line; structure Card `1|a` 论证 list updated to the 11-Card top line.
- Gate: `check.mjs` no fault; Term list then Cited list at the tail; no crosser left; `list_broken_links` empty.
- Relink: `term-link -Step relink` cards_changed 0; `-PlanOnly` cards_changed 0, complete true, cards_refused 0.

## Post-digest Stage 2: illustrate (2026-11-29)

- Backup: `D:\zt\backups\zt-before-hamilton2000entrepreneurship-illustrate-2026-11-29.sqlite3` (integrity ok).
- Model levels: `3|b` formal (illustrated); `4|b` empirical (not in Stage 2).
- Module: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\hamilton2000entrepreneurship-3_b.mjs`. Figures written to `3|b` (three parts: 决策顺序, 因果结构, 预测与传导), `3|b|a` (earnings equation (1)), `3|b|a|b` (pure wealth maximization), `3|b|a|d` (error decomposition (2) and the two information structures), `3|b|a|e` (non-money working conditions and risk). The digest's **直觉** sections were right and are kept. The criterion card `3|b|a|c` has no figure (optional).
- Gates: `zt-check --model 3|b --charts`: 5 charts, 0 lint faults, 0 cards without a figure, 0 without a full 直觉. `verify.mjs --model 3|b`: 0 lint faults, 0 render failures, light and dark PNGs inspected (one clipped box in `3|b|a|b` and an arrow over a heading in `3|b|a|d` fixed in a second write). `check-settings`: unchanged against the baseline (settings all in the setting part, the same 2 advice lines). `check-model --stage final` pass, `check-network` clean, `check-premises` none used before their card, `zt-check --model 3|b --skip-shared` faults 0 (3 pre-existing R20 advisories on chapter cards). A rerun of `apply.mjs` prints `same` for every Card.
- Final relink: `term-link -Step relink` cards_changed 0; `-PlanOnly` cards_changed 0, complete true, cards_refused 0. `list_broken_links` empty.

## Claude's explanation cards (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ-all-explain-20261219.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `3\|b` | formal | `3\|b\|c` | 2 | 8 |
| `4\|b` | empirical | `4\|b\|c` | 3 | 6 |

21 cards in all. Gate: `explain-model.mjs check` 2 models, 21 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `4|b|a|2|a`, `4|b|a|2`, `4|b`: the title said that both the draw and the EAD include net capital gains. Only the EAD does (Section III.A).
- **The paper's own statement, note added:** `4|b|a|5|b`: Section IV says that the 25-year present value is over 35% lower; the conclusion (Section VII) says over 25%. A broken figure number is also gone.
