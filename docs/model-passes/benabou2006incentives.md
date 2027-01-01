# Post-Digest Model Passes Report: `benabou2006incentives`

- Owner: Xingtong Chen
- Generated: 2027-01-01 01:45 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 0 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-organize-20270101.sqlite3` (made by the main session before the batch).

**Source divisions** (`book.zh.md` headings): 标题、摘要与引言 (no heading of its own), §I 模型 (A 偏好与信息, B 奖励的形象破坏效应), §II 过度合理化效应与挤出效应 (preamble, A 物质奖励, B 形象奖励), §III 荣誉、污名与社会规范 (preamble, A 内生社会规范, B 策略互补性与策略替代性), §IV 拒绝奖励, §V 福利与竞争 (preamble, A 赞助方的激励选择与社会最优, B 道德优越竞争), §VI 结论, 附录 (命题 1, 2 和 3, 4, 6, 7, 9, 10 的证明), 参考文献.

**Final top line** (Cards in each branch, from `check.mjs`):

| Top Card | Division | Cards |
|---|---|---|
| `/1` | 标题、摘要与引言 (with the structure Card `/1|b`) | 8 |
| `/2` | §I (I.A `/2|a`, Model Card `/2|b`, I.B `/2|c`) | 33 |
| `/3` | §II (preamble `/3|a`, II.A `/3|b`, II.B `/3|c`) | 12 |
| `/4` | §III (preamble `/4|a`, Model Card `/4|b`, III.A `/4|c`, III.B `/4|d`) | 40 |
| `/5` | §IV 拒绝奖励 | 7 |
| `/6` | §V (preamble `/6|a`, Model Card `/6|b`, V.A `/6|c`, V.B `/6|d`, Model Card `/6|e`) | 48 |
| `/7` | §VI 结论 | 1 |
| `/8` | 附录 (seven proofs `/8|a` … `/8|g`, each a Side branch) | 8 |
| `/9` | 术语表 | 105 |
| `/10` | 参考文献 | 68 |

**Crossers and how they were settled.** Group 1 held the 引言 and §I: its head became the §I Card, the opening 引言 note (title, abstract and first paragraphs) became the 引言 top Card with the other 引言 notes as its Side chain, and the structure Card moved with it. Groups 2 and 3 matched §II and §III; each single note chain was split into preamble and subsection branches. Group 4 held §IV, the §V preamble and §V.A: its head became the §IV Card, the §V notes went to group 5's head. Group 5 held §V.B, §VI and the first two appendix proofs: its head became the §V Card, the §VI note became the §VI top Card on its own, the two proofs went to the appendix. Group 6 (the other five proofs) became the 附录 Card, and its proof chain was split so each proof is one Side branch in source order. The four Model Cards stay whole (26, 25, 20 and 13 Cards): `/2|b` after §I.A, `/4|b` after the §III preamble, `/6|b` after the §V preamble, `/6|e` after §V.B.

**Leads.** rewrite: `/2` (§I), `/3` (§II), `/4` (§III), `/5` (§IV, no subdivisions, old text a group summary), `/6` (§V), `/8` (附录); root index and structure Card `/1|b` rewritten to the new top line. Titles only: `/1` got `引言：` in front, `/7` got `VI. 结论：`. No demote (no Card-count change).

**Source corrections.** None made. The notes were read for placement against the source headings; no plain contradiction of the source met the eye, but they were not audited line by line.

**Gates.** `check.mjs benabou2006incentives org/benabou2006incentives.tree.json`: no fault. `zt-check --tree benabou2006incentives`: no fault (the first run said `changing read view`; the rerun was clean). `term-link -Step relink`, then `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0.

**Cited Links (2027-01-01).** The `第 n 行` numbers count lines of the bilingual source (scholar file 5307, 1,510 lines), so `map.json` uses its headings down to the subsections and the single proofs. Of 178 place lines in Cited Cards, 174 were retargeted to the Card that now holds the passage (66 Cards edited; 104 引言 lines from `/2` to `/1`), 4 already named the right Card (§IV), 0 were kept as finer Links, 0 had no line number. `addlink.mjs plan` found 0 place lines without a `另见` Link. After the edits: relink and `-PlanOnly` `cards_changed` 0, `complete` true, `cards_refused` 0; `zt-check --tree`: no fault.

## Post-digest Stage 2: illustrate (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-illustrate-20270101.sqlite3` (made by the main session before the batch). Every render went through `renderrun.mjs`, every write through `lockrun.mjs`.

**Heads and modules** (in `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\`):

| Head | Module | Figures | Axis charts from the model's formulas |
|---|---|---|---|
| `2|b` | `benabou2006incentives-2_b.mjs` | 5: Model Card (3 parts), `|a`, `|a|b`, `|a|c`, `|a|2|b|b` (figure 2A rebuilt with the kit) | figure 2A with a $\bar\mu_a$ slider and figure 2B with a $\theta$ slider, computed from (12)–(13) and the paper's calibrations; figure 2A card: six curves with $y_1$, $y_2$ computed |
| `4|b` | `benabou2006incentives-4_b.mjs` | 6: Model Card (3 parts), `|a`, `|a|b`, `|a|c`, `|a|d`, `|a|1|a` (figure 3A rebuilt with the kit) | $\Psi(v_a)$ of the paper's density-$2v_a$ example with $\mu_a$ and $c-y$ sliders; honour/stigma plot (示意 density) |
| `6|b` | `benabou2006incentives-6_b.mjs` | 4: Model Card (3 parts), `|a`, `|a|b`, `|a|c` | $\bar W^s(y)$ of the uniform example with $y^s$, $y^m$, $y^c$ marked and a $\mu_a$ slider (示意: $c$, $B$, $\bar e$ not given by the paper) |
| `6|e` | `benabou2006incentives-6_e.mjs` | 4: Model Card (3 parts), `|a`, `|a|b`, `|a|c` | region of the separation condition $c^H-c\le\mu_a(v_a^H-v_a^L)$ (示意) |

19 figures in all. **直觉**: every owned 设定/假设 Card (13) and the 定义 Card `4|b|a|e` already carried a full digest **直觉**; read and kept (no new 直觉 written, `intuitions = {}`). The two digest axis charts drawn with bare lines (`2|b|a|2|b|b`, `4|b|a|1|a`) were replaced in place by kit `plot()` charts with the same message.

**Gates.** `zt-check --model <head> --charts`: 2|b 5 charts, 4|b 6, 6|b 4, 6|e 4; each 0 lint faults, 0 Cards without a figure, 0 without a full 直觉. `verify.mjs --model <head>` (light and dark): 0 lint faults, 0 render failures for all four. `qa-box.mjs --key benabou2006incentives`: 0/19 charts faulty. `term-link -Step relink` (under the lock) and `-PlanOnly`: `cards_changed` 0, `complete` true, `cards_refused` 0. `check-settings.mjs <head>`: `settings: all in the setting part, as a dependency tree` for all four.

## Claude's explanation cards (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-explain-20270101.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `2\|b` | formal | `2\|b\|c` | 9 | 0 |
| `4\|b` | formal | `4\|b\|c` | 6 | 2 |
| `6\|b` | formal | `6\|b\|c` | 5 | 1 |
| `6\|e` | formal | `6\|e\|c` | 1 | 2 |

30 cards in all. Gate: `explain-model.mjs check` 4 models, 30 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Parts without a card, with the reason:

- `6|e|a|b`: 重述式 (36)，已在 6|e|a 的解读卡 028-cost-36（解读 (36)）中解释
- `4|b|a|b`: 假设无 display 方程：同质关注与 v_y≡1 的作用已在 4|b 的直觉卡与阈值条件解读卡中说明
- `4|b|a|c`: 假设无 display 方程：角点处偏离信念的精炼，在阈值条件解读卡中以链接说明
- `6|b|a|b`: 假设无 display 方程：零和形象、Ψ'>0 与拟凹性已在 6|b 的直觉卡与 (30)、(34) 解读卡中说明
- `6|b|a|c`: 假设无 display 方程：影子成本归一化 α 的作用已在 (33)、(34) 解读卡中说明
- `6|e|a|c`: 假设无 display 方程：c^L 极大、确定性合同与 α=0 已在 (36) 解读卡与均衡定义解读卡中说明

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **Corrected:** `6|b|a|d`: the card said the nondistortionary benchmark takes α^s=1 and B^s=0 while defining y^P≡ē+B^s. It now says nondistortionary taxation means α^s=1 with B^s kept general, and notes that the paper's ideal planner (same preferences, lump-sum taxes) also has B=0. Source: Section V.A before (32) and Proposition 9(1).
- **The paper's own statement, note added:** `8|f`: in the proof of Proposition 9 the paper writes y^m > y^s whenever μ_a > 1+B−c+2ē. Comparing y^m=(B−1+c−μ_a/2)/2 with y^s=B+ē−μ_a/2 gives μ_a/2 > 1+B−c+2ē instead. The PDF (appendix, proof of Proposition 9) prints the factor-less form too. Note added. `6|b|a|2|c|b` already carried this note.
- **Left as it is:** Proposition 2 (as μ̄_a rises, y_1 'rises' and y_2 'falls', yet [y_1,y_2] widens). I recomputed with the Figure 2A numbers (θ=0.2, v̄_y=3, k=1, μ̄_y=0): the interval is about [2.04,3.94] at μ̄_a=25 and about [0.91,6.73] at μ̄_a=44, so y_1 falls and y_2 rises. The PDF prints the same wrong words. `2|b|a|2|b` and `3|b|3` already state the paper's words and the correction, so I changed nothing.
