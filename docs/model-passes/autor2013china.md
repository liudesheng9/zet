# Post-Digest Model Passes Report: `autor2013china`

- Owner: Xingtong Chen
- Generated: 2026-12-26 08:29 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=True |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=2 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=8, same_true=2, synced_terms=0 / 22 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-organize-20261226.sqlite3`. Work files: `D:\zt-digest\_post\econ40\autor2013china\` (`b.mjs`, `b1.json`, `b2.json`, `srcfix-0.json`, `srcfix-1.json`, `mkleads.mjs`, `leads.json`, `e1l.json`).

Source divisions: abstract and 引言, I 理论动机与经验方法 (A, B), II 数据来源与度量, III 贸易冲击对制造业就业的影响 (A, B, C), IV 制造业之外 (A, B), V 公共转移支付与家庭收入, VI 出口与贸易的要素含量, VII 效率损失, VIII 结论, 附录 (A 表格, B 理论附录 with A 方差分解 and B 估计引力模型), 参考文献.

Final top line (464 Cards before, 469 now: new Cards for I, II, VI, VII and 附录 B, no demotes):

| Card | Division | Cards |
|---|---|---|
| `/1` | 引言, with the abstract in `/1\|c`, three Event Cards and the structure Card `/1\|l` | 19 |
| `/2` | I (new Card; A `/2\|a`, B `/2\|b`, models `/2\|c`, `/2\|d`) | 89 |
| `/3` | II (new Card) | 7 |
| `/4` | III (preamble `/4\|a`, A `/4\|b`, B `/4\|c`, C `/4\|d`) | 22 |
| `/5` | IV (preamble `/5\|a`, A `/5\|b`, B `/5\|c`) | 28 |
| `/6` | V | 26 |
| `/7` | VI (new Card) | 8 |
| `/8` | VII (new Card; models `/8\|b`, `/8\|c`) | 49 |
| `/9` | VIII 结论 | 5 |
| `/10` | 附录 (A `/10\|b`; B `/10\|c`, a new Card, with B.A `/10\|c\|a` and B.B `/10\|c\|c`) | 32 |
| `/11` | 术语表 | 103 |
| `/12` | 参考文献 | 80 |

Crossers (old group numbers):

- Group 1 held the introduction and section I. The I.A and I.B chains and both models went to a new I Card. The head became the 引言 Card.
- Group 2 held II and III.A–B. The II chain went to a new II Card. The head became the III Card.
- Group 3 held III.C and IV. The III.C note went to III, footnote 31 went beside the III.B note on the supply-driven share. The head became the IV Card.
- Group 4 held V, VI and VII. The VI and VII chains and the two VII models went to two new Cards. Footnote 41 (IV.B) went beside the IV.B closing note. The head became the V Card.
- Group 5 held VIII, appendix A and appendix B.A. The head became the 结论 Card. Footnotes 57–58 (VII) went beside the VII note on the deadweight loss. The appendix A chain went to the appendix Card, and B.A with its model to the new appendix B Card.
- Group 6 held appendix B.B. Its head became the appendix Card, and the B.B chain went under appendix B.
- Every Finding went beside the note that reports it (each note's 印证 line names it).

Calls that could go the other way: the source has one "附录" heading with parts A and B, so it is one top Card, with B as a subsection that has its own lead. The empirical model `/2|d` starts with equations (3) and (4) of I.B and runs through VII; it is filed under I.

Models after the move: `/2|c` (formal, old `1|d`), `/2|d` (empirical, old `1|e`), `/8|b` (formal, old `4|b`), `/8|c` (old `4|c`), `/10|c|b` (formal, old `5|b`).

Leads, all by rewrite: `/1` to `/10` (`/2`, `/3`, `/7`, `/8` new), `/10|c` (new), the structure Card `/1|l`, and the root index. `/2`, `/4`, `/5`, `/10` and `/10|c` have a `小节索引`.

Corrections: the 来源 Links of 58 Findings named the old group Card; they now name the paper. No number or sign in a non-model Card was found to contradict the source. (The III lead names the −0.75 coefficient as Table 2 column 3, the estimate without controls, as the Finding does.)

Gates: `check.mjs` reports no fault, only "464 Cards before, 469 now". `zt-check --tree` says "no fault". `term-link` relink and plan: `complete` true, `cards_changed` 0, `cards_refused` 0. No broken Link names this key.

**Cited Links (2026-12-26).** The `第 n 行` numbers count lines of the bilingual source (scholar file 5293). `map.json` (built by `cited\mkmap2.mjs` from `cited\autor2013china\spec.json`) maps every section and subsection and each footnote that has its own Card (31–41, 57–58), and returns to the subsection after each footnote block. 127 place lines retargeted, 88 already right, 0 without a line number, in 51 Cards. Place lines without a `另见` Link: 0. Gates afterwards: relink and plan `complete` true, `cards_changed` 0, `cards_refused` 0; `zt-check --tree` "no fault".

## Post-digest Stage 2: illustrate (2026-12-26)

Backup: `D:\zt\backups\zt-before-econ40-illustrate-20261226.sqlite3` (made by the main session before the batch). Lock tag `ill-D2`. Every write went through `D:/zt-digest/_post/econ40/lockrun.mjs`.

Heads, in book order: `autor2013china/2|c`, `autor2013china/8|b`, `autor2013china/10|c|b`. The level of `autor2013china/8|c` is `empirical` (`get_model`), so it was not illustrated.

Modules (in `C:\Users\chenx\.claude\skills\zt-model-illustrate\modules\`): `autor2013china-2_c.mjs`, `autor2013china-8_b.mjs`, `autor2013china-10_c_b.mjs`.

- `/2|c` (regional trade model with gravity identification): 5 figures. The Model Card has three parts: the order of solution (setting, gravity equilibrium, eq. (1), eq. (2), (B3)–(B5), (B6)), the causal structure from $\hat A_{Cj}$ and $\hat E_{Cj}$ to $\hat W_i$, $\hat L_{Ti}$ and $\hat L_{Ni}$ with $\rho_i$ as the gate, and eq. (1) as a formal axis chart with a $\rho_i$ slider (示意: the paper gives no weights). Setting `|a`: the two shocks and the two sectors. `|a|b`: the closed channels and a table of the five restrictions. `|a|c`: the three simplifications as chains. `|a|d`: relative transport cost and relative barriers over 1991–2007 (示意). 4 **直觉** kept from the digest (checked, unchanged).
- `/8|b` (employment surplus and the deadweight loss of involuntary unemployment): 5 figures. The Model Card has the order of the argument, the causal structure, and eqs. (7) and (8) computed with an $\eta_h$ slider (units $w_0h_0=1$; the paper's $\eta_h=0.50$ marked). Setting `|a`: the two states. `|a|b`: constant $u_c^0$ against a declining $u_c$ (示意). `|a|c`: the constant-elasticity inverse supply through $(h_0,w_0)$ with an $\eta_h$ slider. The digest's hand-drawn axis chart in the result Card `|a|1|b` was rebuilt with the kit (same message, $\eta_h=0.5$, $w_0'/w_0=0.8$, with sliders and read-outs). 3 **直觉** kept.
- `/10|c|b` (OLS–2SLS variance decomposition): 4 figures. The Model Card has the order of estimation, the causal and selection structure (which shock drives which component, what the instrument moves), and eq. (B2) as a line in the supply share computed from −0.397, −0.746 and −0.029, with the paper's 0.48 (−0.373) and the inverted 0.513 marked, and a table of the three coefficients. Setting `|a`: the terms of (B1). `|a|b`: the orthogonal split as a chain and a projection diagram. The digest's hand-drawn lever chart in the result Card `|a|1|a` was rebuilt with the kit (number line and a 48 / 52 split bar). 2 **直觉**: `|a` rewritten (the old one held a Link), `|a|b` kept without the 补 tag.

Totals: 14 figures, 9 **直觉** sections.

Gates:
- `preview.mjs`: 0 faults for each module.
- `zt-check --model <head> --charts`: 2|c "5 chart(s) in 21 card(s); 0 lint fault(s); 0 card(s) without a figure; 0 card(s) without a full 直觉"; 8|b "5 chart(s) in 16 card(s); 0 …; 0 …; 0 …"; 10|c|b "4 chart(s) in 12 card(s); 0 …; 0 …; 0 …".
- `verify.mjs --model <head>`: 0 lint faults, 0 render failures, 0 Cards without a figure, 0 without a full 直觉, for all three heads, light and dark.
- `qa-box.mjs --key autor2013china`: 14 charts, 0 faulty.
- `check-settings.mjs`: "settings: all in the setting part, as a dependency tree" for all three heads. One fault was found and fixed: the first `8|b|a|1|b` chart named $\alpha$ before its notation row's Card (`first`); the chart now writes $w_0'/w_0$.
- `zt-digest term-link -Step relink` and `-PlanOnly`: `complete` true, `cards_changed` 0, `cards_refused` 0.
