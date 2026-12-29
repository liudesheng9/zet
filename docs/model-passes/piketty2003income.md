# Post-Digest Model Passes Report: `piketty2003income`

- Owner: Xingtong Chen
- Generated: 2026-12-28 21:55 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 21 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-organize-20261228.sqlite3`.

**Source divisions.** Abstract; 一、引言; 二、数据与方法; 三、高收入份额与构成 (A 高收入份额的趋势, B 最高资本收入的长期下降, C 解释假说：累进税制的作用); 四、高工资份额 (A, B, C, D); 五、结论; 参考文献. The source has no appendix.

**Final top line (Cards per top Card).** `1` 一、引言 (85, with the whole-paper empirical model `1|d` of 78 Cards and the structure Card `1|e`), `2` 二、数据与方法 (6), `3` 三、高收入份额与构成 (32, with the model `3|c|d`), `4` 四、高工资份额 (29, with the model `4|e|b`), `5` 五、结论 (7), `6` 术语表 (75), `7` 参考文献 (45).

**Crossers.** Group 1 held the abstract, §一 and §二; group 2 held §三.A–B; group 3 held §三.C and §四–§四.B; group 4 held §四.C–D and §五. The chains were cut at the subsection borders, each subsection chain became a Side branch of its section, and the §二 head `1|c|5` became a top Card. The §二 footnotes 10–14, which the source prints at the start of §三.A, moved back to §二 (`2|a|3|a`). The 21 Findings now stand beside the notes that cite them (`印证` lines). The models stay whole: `1|d` under §一 (its question opens the paper), the progressive-tax model under §三.C (`3|c|d`, s04.md:1), the social-norms model under §四.D (`4|e|b`, s08.md:1).

**Leads.** The four old group-summary Cards were rewritten: `1` as the §一 head, `3` as the §三 summary lead, `4` as the §四 summary lead, `5` as the §五 head. The root index and the structure Card `1|e` were rewritten to the new top line. Corrected the footnote Card `2|a|3|a`: its sentence "本组开头保留了第二节遗留的五条方法脚注" and its title now state that it holds the §二 footnotes 10–14. No source correction was needed.

**Gates.** `check.mjs`: no fault, Card count unchanged. `zt-check --tree piketty2003income`: no fault. `term-link relink`: cards_changed 0; `-PlanOnly`: cards_changed 0, complete true, cards_refused 0.

**Cited Links (2026-12-28).** The place-line numbers count lines of the bilingual source (cache file 5427), so `map.json` uses its headings. Retargeted 139 lines in 37 Cited Cards, kept 0. Added 10 Links (5 Cards, all §三.B lines 343–507, to `3|b`). 0 without a line number. Relink and `zt-check` gates clean afterwards.

## Claude's explanation cards (2026-12-28)

Backup: `D:\zt\backups\zt-before-helium40-explain-20261228.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `1\|d` | empirical | `1\|d\|e` | 1 | 7 |
| `3\|c\|d` | concept | `3\|c\|d\|b` | 0 | 1 |
| `4\|e\|b` | concept | `4\|e\|b\|b` | 0 | 1 |

13 cards in all. Gate: `explain-model.mjs check` 3 models, 13 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `1|d|a|3|a`: 加回资本利得的口径只改水平，在基准规格与 1944 年估计的解读卡中读出
- `1|d|a|3|b`: 含利得重排口径只改水平，在基准规格与 1944 年估计的解读卡中读出
- `1|d|a|3|c`: 收入来源拆分在 1998 年前 0.01% 工资占比的解读卡中读出
- `1|d|a|3|d`: 资本利得占比是记账口径，读者一看即懂
- `1|d|a|3|e`: 高工资份额口径在 1998 年前 1% 工资份额的解读卡中读出
- `1|d|a|3|f`: 高管薪酬比只是代理序列，换分母不换问题
- `1|d|a|3|g`: 遗产均值口径在前 0.01% 遗产估计的解读卡中读出
- `1|d|a|3|h`: 跨国口径只加国家下标，在三国分化的解读卡中读出
- `3|c|d|a`: 税制环境设定在模型直觉卡中读出，无显示式
- `4|e|b|a`: 两组事实在模型直觉卡中读出，无显示式

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `1|d`: the main-estimates table row of `1|d|a|5|i` (1944 top 1% share 10.54) gave as its specification "未命名表 s03-1 15.39", which is the 1939 P99–100 value; it now reads "表 II（续）第 (6) 列（1944 行）" (Table II continued, column (6) P99–100, 1944 row = 10.54). No other card or draft carried the 15.39 citation.
- **Left as it is:** standard errors in 10 estimate cards (`1|d|a|5|h`, `5|i`, `5|k`, `5|l`, `5|n`, `5|o`, `5|p`, `7|f`, `7|g`, `7|h`): Tables II, III and IV are measured income and wage shares and print neither a standard error nor a t statistic, so "表中没有给出" is right.
