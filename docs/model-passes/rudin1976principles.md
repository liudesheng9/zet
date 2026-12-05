# Post-Digest Passes Report: `rudin1976principles`

- Owner: Xingtong Chen
- Book: Walter Rudin, *Principles of Mathematical Analysis* (3rd ed., 1976), digested by `zt-math-digest`

## Stage 1: Literature organize (`zt-literature-organize`), 2026-12-05

The owner asked for this run (`/zt-literature-organize rudin1976principles`). The request was to follow the book's own structure and the logical relations between the Cards. The pass ran on the live box (`D:\zt`), and the tree was not locked. The backup is `D:\zt\backups\zt-before-rudin1976principles-organize.sqlite3`.

### Source structure

The book has 11 chapters. Each chapter has numbered sections, the theorems inside them carry numbers such as 3.43, and each chapter closes with its exercises. Chapter 1 also has an appendix, which constructs the real field from the rationals. Chapter 11 opens with an untitled introduction. The book has no Parts. The chapters are therefore the top line, and the sections are their Side branches.

### Shape

The digest left 108 group Cards on the top line, one for each digest group, followed by the Term list (`/109`) and the Cited list (`/110`). Many groups started a chapter and also held its first section, and a few groups held two sections. The tree now has this top line:

| Top Card | Division | Cards |
|---|---|---:|
| `/1` | 第 1 章 实数系与复数系 (with the chapter appendix) | 325 |
| `/2` | 第 2 章 基本拓扑学 | 467 |
| `/3` | 第 3 章 数值序列与级数 | 625 |
| `/4` | 第 4 章 连续性 | 333 |
| `/5` | 第 5 章 微分 | 221 |
| `/6` | 第 6 章 黎曼-斯蒂尔杰斯积分 | 347 |
| `/7` | 第 7 章 函数序列与函数项级数 | 390 |
| `/8` | 第 8 章 某些特殊函数 | 405 |
| `/9` | 第 9 章 多元函数 | 476 |
| `/10` | 第 10 章 微分形式的积分 | 545 |
| `/11` | 第 11 章 勒贝格理论 | 542 |
| `/12` | 全书论证结构 (the digest's structure Card) | 1 |
| `/13` | 符号表 (78 symbols) | 1 |
| `/14` | 术语表 (418 Terms) | 535 |
| `/15` | 参考文献 (38 works) | 39 |

Each chapter opens on a summary Card that gives the chapter's question, its path through the sections, and its conclusion. Then comes `小节索引：`, with one line per section, then `在全书中的位置：`, then the source line. Under the summary, the chapter's Side branches come in this order:

1. The chapter's theory Model Card (`X|a`). This is the digest's statement of the chapter's whole theory.
2. The chapter's preamble, where the book has one. These are the opening Cards of chapters 4, 5, 6, 7, 10 and 11 (`X|b`). In chapter 1 the preamble is the book's own section 引论 (`1|b`).
3. The sections, in the book's order.
4. The chapter's appendix (chapter 1 only, `1|i`).
5. The exercises.

The old head of each chapter now opens the section it covers, under a section title. Thirteen sections that the digest filed as several groups have a summary Card of their own:

- Chapter 3: 收敛序列 (`3|b`), 柯西序列, 上极限与下极限, and 级数的加法与乘法.
- Chapter 5: 实函数的导数 (`5|c`).
- Chapter 7: 等度连续的函数族.
- Chapter 8: 三角函数.
- Chapter 9: 线性变换 (`9|b`) and 微分.
- Chapter 10: 微分形式.
- Chapter 11: 勒贝格测度的构造, 可测函数, and 积分.

This makes 24 new summary Cards: 11 for the chapters and 13 for the sections. No other Card was created or deleted. The type counts before and after match, except for the +24 Idea Cards.

The root Card's index lists the 11 chapters with their main claims, then the structure Card (`/12`), the notation Card (`/13`), the source documents, the Term list (`/14`), and the Cited list (`/15`).

### Crossers settled

Each crosser below is a digest group that held parts of two divisions. Its head Card stayed with the division that holds most of its content. The other Cards moved to their own division, and the head Card was trimmed and retitled for the division it now opens.

- `/5` 扩充实数系与复数域: split. 扩充实数系 became its own section (`1|f`), and the head Card now covers only 复数域 (`1|g`, §1.24–§1.35).
- `/21` 上下极限例示: its comparison note for 某些特殊序列 moved to that section (`3|f`). The head Card now covers only §3.18–3.19 (`3|e|b`).
- `/29` 交错级数与绝对收敛: Theorems 3.43–3.44 (alternating series, power series on the circle) moved to 分部求和 (`3|l`), where the book proves them. The head Card now covers only 绝对收敛 (`3|m`).
- `/40` 第 4 章收尾: §4.32–4.34 became the section 无穷极限与无穷远处的极限 (`4|i`). The head Card now covers only the 26 exercises (`4|j`).
- `/44` 导数的连续性与洛必达法则: split into 导数的连续性 (`5|e`, §5.12) and 洛必达法则 (`5|f`).
- `/45` 高阶导数与泰勒定理: split into 高阶导数 (`5|g`) and 泰勒定理 (`5|h`).
- `/95` 第 11 章引言与集合函数: the 引言 went to the chapter's preamble (`11|b`). The head Card now covers only 集合函数 (`11|c`), and its range sentence now links chapters `/1` to `/10`.
- `/100` 测度空间与可测函数: 测度空间 became its own section (`11|e`). The head Card now covers only 可测函数 (`11|f|a`, §11.13–§11.17).
- Digest groups that split one section across several top Cards were joined under one section summary. Examples are `/15`–`/16` (收敛序列 and 定理 3.4, now `3|b`), `/18`–`/19` (柯西序列, `3|d`), `/20`–`/21` (上极限与下极限, `3|e`), `/64`–`/65` (三角函数 and 8.7, `8|d`), `/70`–`/71` (线性变换, `9|b`), `/72`–`/73` (微分, `9|c`), `/86`–`/89` (微分形式, `10|g`), `/96`–`/99` (勒贝格测度的构造, `11|d`), and `/103`–`/104` (积分, `11|h`).
- Groups with a number or a theorem as their title now have section titles: 第 37 组 became 连续性与连通性 (`4|f`), 第 97 组 became 正则集合函数实例、延拓目标与外测度 (`11|d|b`), and 定理 3.20 became 某些特殊序列 (`3|f`).

### Sentences the moves made false

Links follow moves, so most text stayed true. A scan of all 4,679 non-list Cards found two kinds of sentence that the moves made false, and 14 Cards were corrected:

- Ten Links that named a whole chapter but pointed to the chapter's old first group, which is now a section. Examples are "第 11 章勒贝格理论（`11|c`）" and "第 7 章（`7|c`）". They now point to the chapter Card. Links that name a chapter and a section of it on purpose were kept.
- Four Cards that named digest groups ("第 18 组", "第 59 组", "前一组"). They now name the section, or "本节". The head of 某些特殊序列 (`3|f`) was rewritten, because the comparison note it pointed back to now sits inside its own section (`3|f|a`).

Some section heads that came from the digest's first Card of a chain keep a claim title rather than the section's name. Examples are `4|i` (无穷极限与无穷远处的极限), `5|f` (洛必达法则), and `11|e` (测度空间). Their source lines name the section, and the chapter summaries name them in their 小节索引.

Model Cards and Theory Cards stayed whole, filed where they start. Proof chains (Direct lines) moved with their heads (`X..Z after Y`).

### Calls that could go the other way

- **The structure Card and the notation Card are top Cards** (`/12` and `/13`), before the Term and Cited lists. Both describe the whole book. The alternative is to put them as Side branches of the root's first chapter, but that would hide them inside chapter 1.
- **The Theory Card stands first in each chapter**, before the preamble and the first section. It states the chapter's whole theory, so it reads as a second-level summary. The alternative is to put it after the sections as a review.
- **Section summaries only where a section spans several digest groups.** A section that the digest filed as one group keeps its old head, retitled where needed. Its Direct chain is the section.
- **Split rather than tie-break.** Each crosser of two book sections (`/5`, `/44`, `/45`, `/100`) was split into its two sections, and the head Card stayed with the section that its own text covers most. The skill's tie rule (the head goes to the later division) was not needed.
- **Chapter preambles as a branch before the sections.** The digest wrote a short opening Card for six chapters. Each stands as `X|b`, before the first section. The alternative is to fold it into the chapter summary, but the summary states only what the Cards under it state.

### Mechanics

- The tree is large (5,229 Cards, 4,029 of them Model Cards), so the chapters were organized by parking: each chapter was finished at the tail, parked as a Side branch of the first top Card, and moved back with `after`, from the last-parked chapter to the first.
- A demote of a top-line chapter head renames the whole top line and rewrites about 100,000 Term macros. This is too long for the 240 s limit of `zt-digest call`, which `leads.mjs` uses. Those 11 demotes ran through the MCP `apply_batch` tool (preview, then commit with the plan hash), with the same items `leads.mjs` builds. The section-level demotes ran through `leads.mjs`.
- Term names of one character (序, 域, 弧, 基, 秩, 环) were left out of the Term linking of the new text, because they matched inside other words (for example 阿基米德).

### Gates

| Gate | Result |
|---|---|
| `check.mjs` against the baseline snapshot | no structural fault |
| `zt-check --tree rudin1976principles --snapshot …` | the only fault is the Card count (5,229 → 5,253), which is the 24 new summary Cards |
| `list_broken_links` | 0 broken Links in this tree |
| summary form | 24 of 24 summaries have `小节索引：`, `在全书中的位置：` and `来源：` |
| outline walk against the source's division list | all 11 chapters, the chapter 1 appendix, and every section in the book's order |
| `term-relink.ps1` | 12 Cards changed, 50 Term links added, 0 refused |
| `term-relink.ps1 -PlanOnly` (second plan) | 0 Cards changed |

Stage 2 (`zt-model-illustrate`) was not run.
