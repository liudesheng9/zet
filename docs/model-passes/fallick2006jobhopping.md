# Post-Digest Model Passes Report: `fallick2006jobhopping`

- Owner: Xingtong Chen
- Generated: 2026-11-29 15:23 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=1 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 0 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-11-29)

- Backup: `D:\zt\backups\zt-before-iof17-organize-2026-11-29.sqlite3` (batch backup for the 17 IOF papers; no separate backup for this tree).
- Prerequisites: tree unlocked; `get_terms` coverage missing 0 (13 rows, 13 published). The run report's `termcards plan_stale` gap is understood (Term Cards were published after the report).
- Source divisions (`book.zh.md` headings): I. 引言 (with the abstract), II (A, B, C), III (A, B), IV. 结论, then the reference list.
- Top line now: `1` I. 引言, `2` II. 人力资本外部性、集聚经济与竞业禁止协议, `3` III. 实证结果, `4` IV. 结论, `5` 术语表, `6` 参考文献.
- Subdivisions as Side branches of their lead: II → `2|a` II.A (with `2|a|1`), `2|b` II.B (with `2|b|1`), `2|c` II.C, `2|d` the formal model; III → `3|a` §III preamble (three questions), `3|b` III.A (with `3|b|1`), `3|c` III.B (`3|c` to `3|c|6`), `3|d` the empirical model.
- Crossers and how each was settled:
  - Old `3|a` (§II.C, non-compete covenants) headed the III branch: moved to II as `2|c`; its old Direct chain (the whole of §III and §IV) stayed in III.
  - Old `3|a|a` (§II.B notes 12–13) rode with the §II.C card: moved beside the §II.B threshold card it annotates, now `2|b|1|a`.
  - Old `3|a|11` (§IV conclusion) sat at the end of the III chain: moved to the top line as `4`.
  - Old `2|a` chain held II.A and II.B: II.B (`2|a|2..2|a|3`) split off as its own Side branch `2|b`.
  - The 11 Finding Cards (old `3|c`–`3|m`) sat flat under III: each is now a Side branch of the Card that states its result (III.A: `3|b|1|a`, `3|b|1|b|a`; III.B: `3|c|a`, `3|c|1|a`–`b`, `3|c|2|a`–`b`, `3|c|3|a`, `3|c|4|a`–`c`). The LEHD finding (labelled §III.B) goes to III.A, because the LEHD comparison is in note 17, which belongs to III.A.
- Whole units: formal model `2|d` spans II.A–C and stays whole as the last Side branch of II. Empirical model `3|d` spans III and stays whole as the last Side branch of III.
- Summary leads (rewrite): `2` (II, title, path through A/B/C, 小节索引, 在全书中的位置, 来源) and `3` (III, same form). Root index rewritten for the new top line through a locked `zt-digest call`. Lead `1`, the §II.A head `2|a` (which also carries the §II preamble), and IV `4` were left as they are (no subdivisions).
- Gate: `check.mjs` no fault; the top line follows the source; 术语表 then 参考文献 at the tail; no crosser left; `list_broken_links` empty.
- Term relink: `term-link -Step relink` then `-PlanOnly`: cards_changed 0, complete true, cards_refused 0.

## Post-digest Stage 2: illustrate (2026-11-29)

- Backup: `D:\zt\backups\zt-before-fallick2006jobhopping-illustrate-2026-11-29.sqlite3` (integrity ok).
- Formal heads: `fallick2006jobhopping/2|d` (formal). `3|d` is empirical, so it does not take this stage.
- Module: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\fallick2006jobhopping-2_d.mjs`. Figures were added to the Model Card (three parts: 行动顺序, 因果结构, 研究的变化) and to setting cards `2|d|a`, `2|d|a|b`, `2|d|a|d`, `2|d|a|d|a`, `2|d|a|e`. The digest's **直觉** sections were kept, except the 怎样进入模型 lines of `2|d|a|b` and `2|d|a|d`. Those named later equation numbers, so they were rewritten to name the chapter only.
- Gate: `zt-check --model 2|d --charts`: 6 charts, 0 lint faults, 0 missing figures, 0 missing 直觉. `verify.mjs --model 2|d`: 0 lint faults, 0 render failures, light and dark PNGs inspected. An `apply.mjs` rerun prints `same` for all 6 Cards.
- Step-4 checks, before and after: check-settings unchanged (`settings: all in the setting part`; 2 pre-existing advices). check-model unchanged (self_sufficient true, stage final pass). check-network `clean`. `zt-check --model --skip-shared` faults 0 (unchanged advisory R20). check-premises went from 8 hits to 5. The 3 hits removed came from the rewritten intuitions. The 5 left are pre-existing result-index pointers in chapter cards `2|d|a|1` and `2|d|a|2`, which were not changed here.
- Final Term relink: `term-link -Step relink` changed 1 Card (a Term use in a rewritten 直觉). Then `-PlanOnly`: cards_changed 0, complete true, cards_refused 0. `list_broken_links` empty.

## Claude's explanation cards (2026-12-19)

Backup: `D:\zt\backups\zt-before-econ-all-explain-20261219.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|d` | formal | `2\|d\|c` | 4 | 1 |
| `3\|d` | empirical | `3\|d\|c` | 1 | 6 |

14 cards in all. Gate: `explain-model.mjs check` 2 models, 14 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `2|d|a`: 设定：没有单独的展示式，内容在 (1)、(2)、(4)、(6) 与竞业禁止的解读卡中说明
- `2|d|a|b`: 假设 1：二次成本与技术互补：没有单独的展示式，内容在 (1)、(2)、(4)、(6) 与竞业禁止的解读卡中说明
- `2|d|a|d`: 设定：模块化创新与本地集群：没有单独的展示式，内容在 (1)、(2)、(4)、(6) 与竞业禁止的解读卡中说明
- `2|d|a|d|a`: 假设 2：固定需求与均等获胜概率：没有单独的展示式，内容在 (1)、(2)、(4)、(6) 与竞业禁止的解读卡中说明
- `2|d|a|e`: 设定：竞业禁止协议的契约环境：没有单独的展示式，内容在 (1)、(2)、(4)、(6) 与竞业禁止的解读卡中说明
- `3|d|a|3|a`: 规格：表 1 第 2 列加加州变量：只改变样本、因变量或地区变量，读法在基准方程与对应估计的解读卡中说明
- `3|d|a|3|b`: 规格：表 1 第 3 列加州分 MSA：只改变样本、因变量或地区变量，读法在基准方程与对应估计的解读卡中说明
- `3|d|a|3|c`: 规格：表 1 第 4 列行业内流动：只改变样本、因变量或地区变量，读法在基准方程与对应估计的解读卡中说明
- `3|d|a|3|c|a`: 规格：表 1 第 5 列行业内加加州：只改变样本、因变量或地区变量，读法在基准方程与对应估计的解读卡中说明
- `3|d|a|3|c|b`: 规格：表 1 第 6 列行业内分 MSA：只改变样本、因变量或地区变量，读法在基准方程与对应估计的解读卡中说明
- `3|d|a|3|c|c`: 规格：表 1 第 8 列行业内州对比：只改变样本、因变量或地区变量，读法在基准方程与对应估计的解读卡中说明
- `3|d|a|3|d`: 规格：表 1 第 7 列加州 vs 马省：只改变样本、因变量或地区变量，读法在基准方程与对应估计的解读卡中说明
- `3|d|a|3|e`: 规格：表 2 第 1 列狭窄样本基准：只改变样本、因变量或地区变量，读法在基准方程与对应估计的解读卡中说明
- `3|d|a|3|e|a`: 规格：表 2 第 2 列狭窄加加州：只改变样本、因变量或地区变量，读法在基准方程与对应估计的解读卡中说明
- `3|d|a|3|e|b`: 规格：表 2 第 3 列狭窄分 MSA：只改变样本、因变量或地区变量，读法在基准方程与对应估计的解读卡中说明
- `3|d|a|3|e|c`: 规格：表 2 第 4 列狭窄行业内：只改变样本、因变量或地区变量，读法在基准方程与对应估计的解读卡中说明
- `3|d|a|3|e|c|a`: 规格：表 2 第 5 列狭窄行业内加州：只改变样本、因变量或地区变量，读法在基准方程与对应估计的解读卡中说明
- `3|d|a|3|e|c|b`: 规格：表 2 第 6 列狭窄行业内 MSA：只改变样本、因变量或地区变量，读法在基准方程与对应估计的解读卡中说明
- `3|d|a|3|e|c|c`: 规格：表 2 第 8 列狭窄行业两州：只改变样本、因变量或地区变量，读法在基准方程与对应估计的解读卡中说明
- `3|d|a|3|e|d`: 规格：表 2 第 7 列狭窄两州对比：只改变样本、因变量或地区变量，读法在基准方程与对应估计的解读卡中说明
- `3|d|a|3|f`: 规格：表 3 第 1 列非计算机安慰剂：只改变样本、因变量或地区变量，读法在基准方程与对应估计的解读卡中说明
- `3|d|a|3|f|a`: 规格：表 3 第 2 列非计算机加加州：只改变样本、因变量或地区变量，读法在基准方程与对应估计的解读卡中说明
- `3|d|a|3|f|a|a`: 规格：表 3 第 5 列加入区位商：只改变样本、因变量或地区变量，读法在基准方程与对应估计的解读卡中说明
- `3|d|a|3|f|b`: 规格：表 3 第 3 列非计算机分 MSA：只改变样本、因变量或地区变量，读法在基准方程与对应估计的解读卡中说明
- `3|d|a|3|f|c`: 规格：表 3 第 4 列非计算机两州：只改变样本、因变量或地区变量，读法在基准方程与对应估计的解读卡中说明

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `3|d`, `3|d|a|4|b`, `3|d|a|4|c`, `3|d|a|4|d`, `3|d|a|4|e`, `3|d|a|5|b`, `3|d|a|5|c`, `3|d|a|6|b`, `3|d|a|6|c`: the numbers in brackets in the tables were labelled as standard errors. The notes to the tables say that they are absolute z statistics; the cards now say so, and each number was found in brackets in the paper.
