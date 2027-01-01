# Post-Digest Model Passes Report: `laporta2000agency`

- Owner: Xingtong Chen
- Generated: 2027-01-01 01:45 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 18 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-organize-20270101.sqlite3`. Scratch: `D:\zt-digest\_post\econ25\laporta2000agency\`.

**Source divisions** (`book.zh.md`): 摘要与引言 (unnumbered), I 理论问题 (A 代理问题与法律体制, B 代理与股利：两种观点 with B.1–B.4, C 税收问题), II 数据 (表 III inside), III 实证结果 (A 简单统计, B 回归分析, C 稳健性检验), IV 结论, 附录 A, 附录 B, then the reference list.

**Final top line** (Cards per branch): 1 引言 (7) · 2 I 理论问题 (25) · 3 II 数据 (82) · 4 III 实证结果 (46) · 5 IV 结论 (2) · 6 附录 A (4) · 7 附录 B (1) · 8 术语表 (60) · 9 参考文献 (43). 270 Cards before, 271 after: one new lead (§I.B, a demote).

**Crossers.** All five digest groups crossed divisions. Group 1 (摘要, §I.A, §I.B.1): head stays as 引言; the §I.A chain and the §I.B.1 note went to §I, the concept Model Card to §I.B. Group 2 (§I.B.2–§I.C, §II): head became §I; the §I.B.2, §I.B.3, §I.B.4 chains went under the §I.B lead, the §I.C note beside §I.A, the §II chain (样本、变量) to §II; footnote 1 (printed in §I.B.1) went beside the repurchase note it annotates. Group 3 (表 III, §III.A): head became §II with 表 III and the empirical Model Card; the §III.A chain went to §III. Group 4 (§III.B, §III.C): head became §III; the §III.C chain split off as its own subsection. Group 5 (§IV, 附录 A, 附录 B): head became §IV with the conclusion note; 附录 A (its two notes and the South Africa event) and 附录 B became top Cards. All 36 Findings went beside the note that names them with `印证` (表 III → `3|b`, 表 IV → `4|a|2`, 表 V → `4|a|3`, 表 VI → `4|b|1`, `4|b|2`, `4|b|a`, `4|b`, 表 VII → `4|b|3`, 图 3–4 → `4|c`).

**Models after the move:** `2|b|e` concept (股利代理理论框架, under §I.B), `3|c` empirical (33 国跨国实证检验, under §II where its data start). No Model Card edited.

**Leads.** demote: `2|b` (§I.B summary; the old §I.B.1 note is now `2|b|a`). rewrite: `1` (引言), `2` (§I), `3` (§II), `4` (§III), `5` (§IV), the structure Card `1|e` and the root index. Corrections a move made false: 36 Finding `来源` lines linked old group Cards (`[[…/3]]`, `[[…/4]]`), now the tree root. No Card contradicted the source (spot checks of 表 III–VII numbers and §III.C counts).

**Gates.** `check.mjs`: top line as above, "270 Cards before, 271 now", no fault. `zt-check --tree`: no fault. `term-link relink` then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2027-01-01).** Line numbers match the bilingual source of `cited/plan.json` (`files\5409`, 903 lines). Retargeted 126 `另见` Links in 41 Cards, kept 0, without a line number 0. No place line lacked a `另见` Link (addlink plan: 0 lines). Relink: `cards_changed` 0, `complete` true, `cards_refused` 0; `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate (2027-01-01)

N/A — no formal models. After Stage 1 the tree holds `2|b|e` concept, `3|c` empirical; `zt-model-illustrate` runs on formal Model Cards only. `qa-box.mjs --key laporta2000agency` (through the batch render gate): 0 charts with a fault.

## Claude's explanation cards (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-explain-20270101.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|b\|e` | concept | `2\|b\|e\|b` | 0 | 1 |
| `3\|c` | empirical | `3\|c\|d` | 1 | 7 |

11 cards in all. Gate: `explain-model.mjs check` 2 models, 11 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `3|c|a|4|f`: the location read "未命名表 s08-1 All"; it now reads "表 IV Panel D Div/CF 列" (the Z statistic 2.34** is in the Div/CF column). The uncertainty line now says that the value is the Z statistic of the median test with no separate standard error, and the significance line now gives the 5% level from the table note (* 1%, ** 5%, *** 10%).
- **Corrected:** `3|c|a|5|b`, `3|c|a|5|d`: "原书未写明类型" and "表注未说明显著性水平" were wrong; Table VI's caption states "Standard errors are shown in parenthesis" and its note sets * at 1%. The cards now say standard error and 1% level, and the location labels now name Table VI Panel A row 1, Civil law and GS_decile*Civil columns.
- **Corrected:** the same boilerplate in every other estimate card of the tree: `3|c|a|4|c`, `3|c|a|4|d` (Table III Panel B z statistics, note sets * at 1%), `3|c|a|4|h` (Table V Panel D Z statistic, * at 1%), `3|c|a|5|c`, `3|c|a|5|e`, `3|c|a|5|f`, `3|c|a|5|g`, `3|c|a|5|h` (Table VI standard errors, * at 1%), and the five rows of the Model Card `3|c` main-estimate table (Tables VI and VII standard errors). The garbled location labels ("未命名表 s07-1/s09-1/s10-1 …") of these cards now name the table, panel, row and column. `3|c|a|5|j`, `3|c|a|5|k` and `3|c|a|8|a` were already right.
