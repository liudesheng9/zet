# Post-Digest Model Passes Report: `heckman1997matching`

- Owner: Xingtong Chen
- Generated: 2026-12-22 02:32 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=8, same_true=0, synced_terms=0 / 33 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-21)

- Backup: `D:\zt\backups\zt-before-econ20-organize-20261221.sqlite3` (taken by the main session before the batch).
- Source divisions (`D:\zt-digest\heckman1997matching\book.zh.md`): 摘要, §1 引言, §2 评估问题与随机实验的优势, §3 作为实验替代方案的匹配法, §4 匹配法的扩展, §5 选择偏误函数形式的既有证据, §6 项目参与的决定因素, §7 JTPA 数据, §8 估计参与概率, §9 传统评估偏误度量的分解, §10 验证匹配假设 (10.1 检验统计量, 10.2 实证证据), §11 替代性匹配估计量, §12 评估匹配估计量的表现 (12.1 支撑集问题, 12.2 偏误估计值), §13 条件变量的重要性, §14 地理错配与调查工具 (14.1 SIPP 数据, 14.2 SIPP 匹配结果, 14.3 内部检验), §15 爽约者作为对照组, §16 结论, 附录 A, 附录 B, 附录 C (with 致谢).
- Before: eight digest groups that crossed the source divisions (`/1` §1–3, `/2` §4–7, `/3` §8–10, `/4` §10.1–11, `/5` §12, `/6` §13–14.1, `/7` §14.2–附录 A, `/8` 附录 A–C), then 术语表 `/9` and 参考文献 `/10`. Findings were Side branches of their group Card.
- Final top line (Cards per top Card):
  - `1` 引言：非实验匹配法能否复现随机实验，关键在数据与方法的配合 (11; 摘要 + §1 chain `1|c`, Model Card `1|d` (5), structure Card `1|f`)
  - `2` 2. 评估问题与随机实验的优势 (36; incl. formal Model Card `2|b`, 32 Cards)
  - `3` 3. 作为实验替代方案的匹配法 (7)
  - `4` 4. 匹配法的扩展 (5)
  - `5` 5. 选择偏误函数形式的既有证据 (4)
  - `6` 6. 项目参与的决定因素 (1)
  - `7` 7. JTPA 数据 (33; incl. empirical Model Card `7|b`, 26 Cards; 1982 JTPA Event `7|a|a|a`)
  - `8` 8. 估计参与概率 P(X) (8)
  - `9` 9. 传统评估偏误度量的分解 (21)
  - `10` 10. 验证匹配假设 (60; §10.1 chain `10|c`, §10.2 chain `10|d`; formal Model Card `10|b` (16), empirical Model Card `10|d|a` (23))
  - `11` 11. 替代性匹配估计量 (7)
  - `12` 12. 评估匹配估计量的表现 (40; §12.1 `12|c`, §12.2 `12|d`; empirical Model Card `12|b` (23))
  - `13` 13. 条件变量的重要性 (16)
  - `14` 14. 地理错配与问卷错配 (36; §14.1 `14|c`, §14.2 `14|d`, §14.3 `14|e`; empirical Model Card `14|b` (22))
  - `15` 15. 爽约者作为对照组 (15)
  - `16` 16. 结论 (5)
  - `17` 附录 A (8), `18` 附录 B (7), `19` 附录 C (3)
  - `20` 术语表 (107), `21` 参考文献 (54)
- Crossers: every group except `/5` crossed a division. Settled by splitting each group's note chain by `来源` into Side chains, one per division. Each Model Card stays whole and is filed under the division where it starts: `1|d` §1, `2|b` §2, `7|b` §7, `10|b` §10, `10|d|a` §10.2, `12|b` §12, `14|b` §14. All 66 Finding Cards were placed beside the note named in their "这一结果印证" line. The Table 1 Card went beside the §3 note that discusses it (`3|a|3|a`). The Table 5 Card (filed in `/6`) and its two findings went to §12.2 (`12|d|a`).
- Leads: eight group Cards rewritten as the leads of 引言, §4, §8, §10, §12, §13, §14 and 附录 A. Ten demotes (new summary Cards) for §2, §3, §5, §7, §9, §11, §15, §16, 附录 B and 附录 C. §6 is one note, retitled as the division head. Root index and structure Card `1|f` rewritten (divisions in order with 关键卡片, 模型, 事件, 附录, 参考列表).
- Source correction: `12|d` repeats the prose claim that the adult-male raw mean bias (−337 dollars a month) is "nearly 9 times" the programme impact. Table 5(a) gives 775% (about 7.8 times). A 解释 sentence now records the table value. Note: the Table 1 Card keeps its location label "§8 表 1" (where the table is printed); it is discussed in §3 and §7.
- Gates: `check.mjs heckman1997matching <org snapshot>` — `475 Cards before, 485 now` (ten demotes), no other fault; `zt-check --tree heckman1997matching` (under the lock) — `no fault`; `term-link -Step relink` then `-PlanOnly` — `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2026-12-21).** The 另见 Links of the Cited list now point at the Card that holds the cited passage (map: `D:\zt-digest\_post\econ20\cited\heckman1997matching\map.json`, source line numbers of the bilingual source file that the Cited plan read). 207 place lines in 47 Cited Cards retargeted, 0 kept, 0 without a line number; Term Cards carry no such Links. The Table 1 lines (labelled §8 表 1, lines 595/603) map by line number to 3|a|3|a, where Table 1 now stands under §3. Gates: term-link relink then -PlanOnly cards_changed 0, complete true, cards_refused 0; zt-check --tree no fault.

## Post-digest Stage 2: illustrate (2026-12-21)

- Owner: Xingtong Chen
- Backup: `D:\zt\backups\zt-before-econ20-illustrate-20261221.sqlite3` (taken by the main session before the batch).
- Heads: `heckman1997matching/2|b` and `heckman1997matching/10|b` (formal Model Cards, econometric). Modules: `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\heckman1997matching-2_b.mjs`, `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\heckman1997matching-10_b.mjs`. Every write ran under `lockrun.mjs heckman1997matching`.
- Figures, `2|b` (9):
  - `2|b` Model Card, three parts: the identification order with a table of the three methods; the causal and selection structure X = (T, Z) → P(X), U0 → D as the bias source; Table 2 (ENP panel) as a formal axis bar chart of B̂, B̂1, B̂2, B̂3 for the four groups (adult men −342/218/−584/23, adult women 33/80/−78/31, male youth 20/142/−131/9, female youth 42/74/−67/35), with the bootstrap s.e. table and what each method removes.
  - `2|b|a` Δ = Y1 − Y0 and the observability table by group.
  - `2|b|a|b` the split of X into T and Z.
  - `2|b|a|c` (A-1) as a graph and (A-2) as a number line.
  - `2|b|a|d` (A-1), (A-3), (A-4) compared.
  - `2|b|a|b|a` (A-3′)/(A-4′).
  - `2|b|a|e` the conditional difference-in-differences schematic (示意).
  - `2|b|a|2|b` (定义) common support as two densities with S10 and the non-overlap shaded, slider for the position of the non-participant density (示意).
  - `2|b|a|3|e` (定义) the trimmed support S_q: estimated densities with the threshold c_q (示意).
- Figures, `10|b` (3):
  - `10|b` Model Card, three parts: the test order and the six null hypotheses with their statistics; the statistic's structure (two groups, one kernel and bandwidth, the leading bias ½m″(p)(C2/C1)a² cancels under the null, central χ²); the local linear weights of (11) against ordinary kernel weights at p, computed exactly from the biweight kernel for a uniform design of P on [0, 1] (stated), sliders for p and the bandwidth (paper: 0.06), and the symmetric pairing of L for t = 4, 5, 6.
  - `10|b|a` the biweight kernel G(s) computed exactly (C1 = 1/7, C2 = 1/49, C3 = 5/343) and the six hypotheses in a 3 × 2 table.
  - `10|b|a|b` the interior point (window of 0.06) and the bandwidth rate region between N^−1 and N^−1/5 on log axes.
- 直觉: 1 rewritten (`2|b|a|2|a`, whose 怎样进入模型 line cited "(A-5′)" bare, zt-check cite); all other digest 直觉 kept as written.
- Gates:
  - preview: `2|b` `9 figure(s); 0 fault(s)`, `10|b` `3 figure(s); 0 fault(s)`; every PNG looked at.
  - apply `--write`: `written 9, errors 0` (+ `written 1, errors 0` for the 直觉), `written 3, errors 0`.
  - `zt-check --model "heckman1997matching/2|b" --charts`: `9 chart(s) in 32 card(s); 0 lint fault(s); 0 card(s) without a figure; 0 card(s) without a full 直觉`.
  - `zt-check --model "heckman1997matching/10|b" --charts`: `3 chart(s) in 16 card(s); 0 lint fault(s); 0 card(s) without a figure; 0 card(s) without a full 直觉`.
  - `verify.mjs --model`: `2|b` `9 chart(s) in 32 card(s); 0 lint fault(s); 0 render failure(s); 0 card(s) without a figure; 0 card(s) without a full 直觉`; `10|b` `3 chart(s) in 16 card(s); 0 lint fault(s); 0 render failure(s); …`.
  - `qa-box.mjs --key heckman1997matching`: `0/12 charts faulty, 0 faults`.
  - `term-link -Step relink`: `complete true, cards_changed 0, links_added 0, cards_refused 0`; then `-PlanOnly` (one "changing view" re-read): `cards_changed 0, complete true, cards_refused 0`.

## Claude's explanation cards (2026-12-21)

Backup: `D:\zt\backups\zt-before-econ20-explain-20261221.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `1\|d` | concept | `1\|d\|b` | 0 | 1 |
| `2\|b` | formal | `2\|b\|c` | 19 | 1 |
| `7\|b` | empirical | `7\|b\|c` | 3 | 2 |
| `10\|b` | formal | `10\|b\|c` | 7 | 1 |
| `10\|d\|a` | empirical | `10\|d\|a\|c` | 3 | 3 |
| `12\|b` | empirical | `12\|b\|c` | 2 | 4 |
| `14\|b` | empirical | `14\|b\|c` | 1 | 3 |

57 cards in all. Gate: `explain-model.mjs check` 7 models, 57 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `1|d|a`: 四项数据特征的设定没有式子，内容已由直觉卡与机制卡 1|d|a|1 解读。
- `7|b|a|2|a|a`: 与 ENP 分解同一个式子，只换对照组为 SIPP；结果在直觉卡与 7|b|a|4|f 的解读中比较。
- `7|b|a|2|a|b`: 与 ENP 分解同一个式子，只换对照组为爽约者；结果在直觉卡与 7|b|a|4|f 的解读中比较。
- `10|d|a|a|2|a`: 残差版检验与基准统计量同形，残差与 beta 误差的读法见 10|d|a|a|5|b 与 10|b|a|1|b 的解读。
- `10|d|a|a|2|a|a`: 只改方差中是否计入 beta 误差，结果与读法见 10|d|a|a|5|b 的解读。
- `12|b|a|2|a|a`: 与 12|b|a|2|a 同一个偏误式，只把结果换成前后差分；已在该式的解读与 12|b|a|4|b 中说明。
- `12|b|a|2|a|b`: 与 12|b|a|2|a 同一个偏误式，只换预测变量集；结果见 12|b|a|5|c 的解读。
- `14|b|a|2|a`: 与 12|b|a|2|a 同一个偏误式，只换对照组；结果见 14|b|a|3|c 的解读。
- `14|b|a|2|a|a`: 同一偏误式的双重差分版本；结果见 14|b|a|3|c 与假设 14|b|a|1|a 的解读。
- `14|b|a|2|b`: 同一偏误式，只换对照组为爽约者；结果见 14|b|a|4|c 的解读。

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `14|b|a|4|e`: the estimate block gave the adult-male row of Table 7 (value 16, standard error 37) and the 量级 section explained it as a misread script row; it now gives the male-youth regression-adjusted local linear matching bias, value 88, standard error 38, and the 量级 section states only the male-youth Ave. 1 to 6 row (84 (31), 99 (34), 88 (38); 419%, 255%, 1258% of Control-ENP). The same row of the main-estimates table in the Model Card `14|b` now reads 88 / 标准误 38. Paper: Table 7, lower panel (Male youth, Ave. 1 to 6), Section 15. The chapter card `14|b|a|4`, the table card `14|b|a|4|b` and Claude's drafts already gave the right numbers.
- **Left as it is:** standard errors filled in 0 cards. `10|d|a|a|5|b` is a p-value from the Section 10 residual-test table, and `12|b|a|3|b` is the 'Bias from non-overlap' column of the Section 12 support table; neither table prints a standard error or a t statistic for these values, so '表中没有给出' is correct.
