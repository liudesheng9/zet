# Post-Digest Model Passes Report: `obermeyer2019dissecting`

- Owner: Xingtong Chen
- Generated: 2027-01-01 01:45 UTC

## Stage Summary

| Stage | Status | Details |
|---|---|---|
| Step 6.5 Tail-List Placement (`S4`) | `ok` | moved=False |
| Step 7a Gate Triage (`S7`) | `clean` | reasons=[] |
| Step 7b Stage 4 Import | `ok` | rounds=0 |
| Step 7c Stage 5 Evidence Dialogue | `ok` | pairs=0, same_true=0, synced_terms=0 / 14 |
| Final `term-link -PlanOnly` | `ok` | cards_changed=0, cards_refused=0, complete=True |

## Decoupled External Skills (Kept Separate per `S4`–`S6`)

- Creative `zt-literature-organize`: run separately on Neon/Opus if bespoke section/crosser layout is needed.
- `zt-model-illustrate`: run separately on Neon/Opus after Stage 6 final addresses.
- `zt-term-sync`: run independently; afterward re-run standalone `post-dialogue` for incremental cross-book pairs.

## Post-digest Stage 1: literature organize (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-organize-20270101.sqlite3` (taken by the main session). Scratch: `D:\zt-digest\_post\econ25\obermeyer2019dissecting\`.

**Source divisions** (`book.zh.md`, Science research article with unnumbered run-in heads): eScholarship cover (metadata) and 摘要 with 引言 under the title heading; 数据与分析策略; 给定风险评分下的健康差距; 偏见机制; 问题表述; 标签选择实验; 与人类判断的关系; 讨论; 补充材料, followed by the Science article-tools page with the editor's summary (健康算法中的种族偏见). No section has subsections. The bilingual source file (scholar 8766) also prints 参考文献与注释 (45 entries) and 致谢 between 讨论 and 补充材料; `book.zh.md` omits both, so the digest has no Cards for them.

**Final top line** (Cards per branch): `1` 引言（含发表信息与摘要）(12, concept model `1|c`, structure Card `1|g`) · `2` 数据与分析策略 (62, empirical model `2|b`) · `3` 给定风险评分下的健康差距 (8) · `4` 偏见机制 (10) · `5` 问题表述 (3) · `6` 标签选择实验 (6) · `7` 与人类判断的关系 (7) · `8` 讨论 (7) · `9` 补充材料 (2) · `10` 术语表 (41). 153 Cards before, 159 after: six new section Cards (`2`, `3`, `5`, `6`, `7`, `9`).

**No 参考文献 top Card.** The tree has no Cited list: `book.zh.md` has no reference list and the Cited plan found 0 rows. 术语表 is the last top Card. Building a Cited list from the bilingual file is outside this stage.

**Crossers and how they were settled.** All three groups were crossers. Group 1 (引言, 数据与分析策略, 健康差距): its head stays as 引言 with `1|b..1|b|4`, the concept model and the structure Card; the author note (old `1|b|5|a`, front matter) moved beside the metadata Card `1|b`; the 数据 chain (old `1|b|5..1|b|8`) with the empirical model (old `1|d`; its source runs from s02 on) went to a new `2`; the 健康差距 chain (old `1|b|9..1|b|11`, with Table 1) to a new `3`. Group 2 (偏见机制, 问题表述, 标签选择实验): its head leads 偏见机制 (most content); the 问题表述 chain (old `2|a|3..2|a|4`) and the 标签选择 chain (old `2|a|5..2|a|6`) went to new `5` and `6`. Group 3 (与人类判断, 讨论, 补充材料): its head leads 讨论 (old `3|a|2..3|a|5`); the 与人类判断 chain (old `3|a..3|a|1`, with Table 3) went to a new `7`; the 补充材料/editor-summary note (old `3|a|6`) to a new `9`. Tables and figures stand beside the note that discusses them, not where the layout prints them: Table 2 (printed inside 讨论) beside `6|a`; Figure 2 (printed in 问题表述, discussed in 健康差距) beside `3|a|2`; Figure 3 (printed in 标签选择实验, discussed in 偏见机制) beside `4|a|1`; Table 3 stays with `7|a|1`. Every Finding stands beside the note that reports it. Both models stay whole.

**Leads written** (all `rewrite`, no demote): `1`–`9` (titles `<节名>：<主张>`); the root index and the structure Card `1|g` rewritten to the new top line.

**Corrections.** Seven Finding source lines named an old group Card that now holds another section; they now name their section: `3|a|b`, `3|a|1|a` (`/1` → `/3`), `6|a|b` (`/4` → `/6`), `6|a|1|a` (`/8` → `/6`), `7|a|1|c`–`7|a|1|e` (`/8` → `/7`). No Card contradicts the source (checked 17.7%→46.5%, 26.3%, 1,801, 1,144, 16.5/12.1, 14.1/26.7, 19.2/18.3, P = 0.8348, 26.9, 29.2, 17.2, 3,695,943, 48,772, 7,758, 84% against `book.zh.md`).

**Gates.** `check.mjs`: top line only, `153 Cards before, 159 now` (the six new section Cards). `zt-check --tree obermeyer2019dissecting`: no fault. `term-link -Step relink`: cards_changed 0, complete true, cards_refused 0; `-PlanOnly`: cards_changed 0, complete true, cards_refused 0.

**Cited Links (2027-01-01).** Nothing to retarget: the tree has no Cited Cards, and no Term Card carries a `（第 n 行）` place line. `retarget.mjs plan`: 0 lines; `addlink.mjs plan`: 0 lines (map `D:/zt-digest/_post/econ25/cited/obermeyer2019dissecting/map.json`, bilingual scholar file 8766). Gates as above.

## Post-digest Stage 2: illustrate (2027-01-01)

N/A — no formal models. After Stage 1 the tree holds `1|c` concept, `2|b` empirical; `zt-model-illustrate` runs on formal Model Cards only. `qa-box.mjs --key obermeyer2019dissecting` (through the batch render gate): 0 charts with a fault.

## Claude's explanation cards (2027-01-01)

Backup: `D:\zt\backups\zt-before-econ25-explain-20270101.sqlite3`. Skill `zt-model-setting-explain`, `references/whole-model.md`. Every card is an Idea Card filed as the last Side successor of the part it explains, bound to the card styles `Claude 解读` (lightbulb seal) and `Claude 解读 · 纸面`, and closed by a line that says it is Claude's reading.

| Model | Level | 直觉 | 解读, equation | 解读, statement or estimate |
| --- | --- | --- | --- | --- |
| `1\|c` | concept | `1\|c\|b` | 1 | 0 |
| `2\|b` | empirical | `2\|b\|d` | 1 | 7 |

11 cards in all. Gate: `explain-model.mjs check` 2 models, 11 explanation cards, 0 faults; tree, settings, network, model and chart checks the same as before the pass (tree: no fault); term links converged: yes.

Statements of the digest's own cards found wrong or doubtful while writing, checked against the paper:

- **The paper's own statement, note added:** `2|b|a|8|c` and `2|b|a|8|c|a`: observed 0.192 against the bin-random 0.183 (both SE 0.003), P = 0.8348. The original PDF prints P = 0.8348 too. If the two values were independent, the 0.009 gap would be about 2.1 SE (P≈0.04). They come from the same sample and the test is not stated, so the point cannot be decided. The cards keep P = 0.8348 and no longer ask for a PDF check: they now record the check as a note.

**Cited list (hand build, 2027-01-01).** 参考文献 top Card `obermeyer2019dissecting/11` (last, after 术语表 `10`), 45 rows = the 45 entries under `References and Notes` (lines 365–453 of bilingual file 8766, which `book.zh.md` leaves out; plan run with `-Heading 参考文献与注释`), 45 Cited Cards `11|a`–`11|as`, 53 places, every work cited in the text. Science entries of journal articles print no article title: their title field holds the journal (copied from the entry), and each short title states what the citing sentence says the work is about. `另见` Links: 32 retargeted (30 Cards) to the section Card of their line (map of Stage 1), 21 already right, 0 added. Method (all three papers): the Cited plan opens a list only at a reference heading, and cited-cards matches numbered citations only in brackets, so both stages ran on reading copies whose line numbers equal those of the bilingual scholar file (only characters inside lines changed): `cited\source-references.md` (a blank line made `## References`), then `cited\source-cites.md` (in-text `(5–8)`, `ref. 9` rewritten `[5–8]`, `ref. [9]`; script `D:\zt-digest\_post\econ25\cited\hand\brackets.mjs`). The list was read by script (`hand\gen.mjs`, hand fixes `hand\fix-<key>.json`), `precheck` faults 0, and compared entry by entry with `pdftotext` of the original PDF. Cited Card drafts: two Claude subagents (sonnet, effort medium); every location checked against an index of the bracketed citations (`hand\index.mjs`). The list Card moved to the tail with `batch.mjs`, after 术语表; the root index got the line `- [[<key>/N]] 参考文献`. Backup `D:\zt\backups\zt-before-cited-3-20270101.sqlite3`. Root cause and fix candidates: side-session note `cited-numbered-lists-finding.md`. Gates: `get_cited` 0 faults (45 rows, 45 Cards, 0 missing, 0 unfiled); `term-link -Step relink` cards_changed 35, links added 43, then `-PlanOnly` cards_changed 0, complete true, cards_refused 0; `zt-check --tree obermeyer2019dissecting`: no fault.
