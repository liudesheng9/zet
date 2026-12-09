# Post-Digest Passes Report: `stein2005real`

- Owner: Xingtong Chen
- Book: Elias M. Stein and Rami Shakarchi, *Real Analysis: Measure Theory, Integration, and Hilbert Spaces* (Princeton Lectures in Analysis III, 2005), digested by `zt-math-digest`

## Stage 1: Literature organize (`zt-literature-organize`), 2026-12-08

The owner asked for this run (`/zt-literature-organize stein2005real`). The request was to follow the book's own structure, to study the logical relations between the Cards and the tree structures in depth, and to find the best organization. The pass ran on the live box (`D:\zt`), and the tree was not locked. The backup is `D:\zt\backups\zt-before-stein2005real-organize.sqlite3` (integrity ok).

### Source structure

The book opens with a preface in two parts: the foreword to the four-volume series (2002) and the preface to volume III (2004). An introduction follows. It has an untitled opening, five numbered sections (Fourier 级数：完备化, 连续函数的极限, 曲线的长度, 微分与积分, 测度问题) and a chronology. Then come seven chapters. Each chapter has an untitled opening, numbered sections (some starred as optional, for example 第 1 章 §5* and 第 5 章 §4*), numbered subsections (for example 3.1 有界变差函数), and unnumbered run-in headings (for example 外测度的性质, σ-代数与 Borel 集, Cantor 集). Each chapter closes with its exercises (练习 in 第 1 章, 习题 in the other chapters) and its problems (问题). Chapter 6 ends its text with §6* 附录：谱定理. The book has no Parts. The preface, the introduction and the seven chapters are therefore the top line. Sections, subsections and run-in headings nest below them as Side branches.

The division list was written from `D:\zt-digest\stein2005real\sections\index.md` and the source headings, and it was checked against `book.zh.md`. The OCR lost one run-in heading in 第 4 章 §5.3 (积分算子，特别是 Hilbert-Schmidt 算子, `s56.md:65`). It was added to the list from the text.

### Shape

The digest left 109 group Cards on the top line, one for each digest group, followed by the Term list (`/110`) and the Cited list (`/111`). Each chapter's first group held the chapter's math units (480 units in all, as Side branches) and the chapter's Theory Card. Many groups held a chapter opening together with the first section, or the end of one section together with the start of the next. The tree now has this top line:

| Top Card | Division | Cards |
|---|---|---:|
| `/1` | 前言 (series foreword and volume III preface) | 6 |
| `/2` | 引言 (opening, §1–§5, chronology) | 10 |
| `/3` | 第 1 章 测度论 | 595 |
| `/4` | 第 2 章 积分理论 | 512 |
| `/5` | 第 3 章 微分与积分 | 537 |
| `/6` | 第 4 章 希尔伯特空间：导引 | 530 |
| `/7` | 第 5 章 希尔伯特空间：若干例子 | 470 |
| `/8` | 第 6 章 抽象测度与积分理论 | 789 |
| `/9` | 第 7 章 豪斯多夫测度与分形 | 694 |
| `/10` | 全书论证结构 (the digest's structure Card) | 1 |
| `/11` | 符号表 (80 symbols) | 1 |
| `/12` | 术语表 (316 Terms) | 505 |
| `/13` | 参考文献 (35 works) | 36 |

Each chapter opens on a summary Card that gives the chapter's question, its path through the sections, and its conclusion. Then comes `小节索引：`, with one line per section, then `在全书中的位置：`, then the source line. Under the summary, the chapter's Side branches come in this order:

1. The chapter's Theory Card (`X|a`). This is the digest's statement of the chapter's whole theory, and its 结构 section links the chapter's units.
2. The chapter's opening (`X|b`), retitled 第 N 章引论 (or 导言, 导引, 引言, as the digest named it).
3. The sections, in the book's order. Every section, subsection and run-in heading of the division list has a head Card in its place.
4. The exercises and the problems.

Every division with subdivisions opens on a summary Card, at every level. There are 39 such divisions. The introduction (`/2`) and 第 1 章 §1 预备知识 (`3|c`) already spoke for their whole division, so their heads were rewritten in place. The other 37 heads were demoted: a new summary Card took the head's place, and the old head now opens the part it really covered, under a title that starts with that part's name (for example `3|f|a`, 4 可测函数（开篇）). The 37 new summary Cards are these:

- The seven chapters (`/3` to `/9`).
- 第 1 章: §2 外测度 (`3|d`), §3 可测集与勒贝格测度 (`3|e`), §4 可测函数 (`3|f`).
- 第 2 章: §1 勒贝格积分：基本性质与收敛定理 (`4|c`), §2 可积函数空间 L^1 (`4|d`), §3 Fubini 定理 (`4|e`).
- 第 3 章: §1 积分的微分 (`5|c`), §3 函数的可微性 (`5|e`) with 3.1 有界变差函数 (`5|e|b`), §4 可求长曲线与等周不等式 (`5|f`).
- 第 4 章: §2 希尔伯特空间 (`6|d`), §3 Fourier 级数与 Fatou 定理 (`6|e`), §5 线性变换 (`6|g`) with 5.3 例子 (`6|g|d`).
- 第 5 章: §3 常系数偏微分方程 (`7|e`) with 3.2 主要定理与关键估计 (`7|e|c`), §4* Dirichlet 原理 (`7|f`) with 4.1 调和函数 (`7|f|b`) and 4.2 边值问题与 Dirichlet 原理 (`7|f|c`).
- 第 6 章: §1 抽象测度空间 (`8|c`), §2 测度空间上的积分 (`8|d`), §3 例子 (`8|e`), §4 测度的绝对连续性 (`8|f`), §5* 遍历定理 (`8|g`) with 5.4 遍历保测变换 (`8|g|e`), §6* 附录：谱定理 (`8|h`).
- 第 7 章: §2 豪斯多夫维数 (`9|d`) with 2.1 例子 (`9|d|b`), §3 空间填充曲线 (`9|e`), §4* 贝西科维奇集与正则性 (`9|f`).

No other Card was created or deleted. The tree had 4,650 Cards before the pass (670 Idea, 3,439 Model, 505 Term, 36 Cited) and has 4,687 now. The difference is the 37 new summary Idea Cards.

The root Card's index lists the preface, the introduction and the seven chapters with their main claims. Then it names the structure Card (`/10`), the notation Card (`/11`), the source documents, the Term list (`/12`) and the Cited list (`/13`).

### Placing the math units

Each of the 480 math units (definitions, theorems, lemmas, propositions, corollaries, examples) gives its source line as `sections/sNN.md:line`. The source line puts each unit in exactly one division. The unit was then filed as a Side branch of the first reading note in that division that links it, so that the unit stands beside the note that introduces it. Eleven units had no linking note in their division. They were filed beside the note of their neighbour in source order. Each unit moved whole, with its parts and its Direct chains. The seven Theory Cards stayed whole, one in each chapter, as the chapter's first Side branch.

### Crossers settled

A crosser is a digest group or head Card that held parts of two divisions. Its head Card stayed with the division that holds most of its content. Its other Cards moved to their own divisions, and the head Card was trimmed and retitled for the division it now opens. In each trim, the sentences about the Card's own division were kept verbatim with every Link and Term macro. The sentences about other divisions were removed or replaced by one pointer sentence with a Link to that division. The source lines were corrected to name the division.

- **引言** (`2|e`, `2|g`): the digest joined §2 with §3 and §4 with §5. Each pair was split into its two sections. The heads now cover only §3 曲线的长度 (`2|e`) and §5 测度问题 (`2|g`), with pointers to §2 (`2|d`) and §4 (`2|f`). The opening sentence of §4 (`2|f`) pointed "the first two problems" at the introduction's head and at §3. It now points at §1 and §2.
- **第 1 章** (`3|d|a`, `3|e|a`, `3|e|c`, `3|f|b`): the digest joined the end of §3's opening with the invariance properties, the invariance properties with σ-代数与 Borel 集, and §4's opening with 4.1. Each part now has its own head. For example, `3|f|b` covers only 4.1 定义与基本性质, and its title no longer reads "4 可测函数；4.1 …".
- **第 2 章** (`4|b`, `4|c|a` to `4|c|e`, `4|d|a`, `4|e|a`): the chapter opening, §1's opening and the 第一阶段 were one group. The opening became 第 2 章引论 (`4|b`), and the four 阶段 heads now name their 阶段. The complex-valued functions moved from §2's head to the end of §1 (`4|c|e`), where the book treats them. The continuity of translation moved from §3's head to §2 (`4|d`).
- **第 3 章** (`5|c|a`, `5|e|a`, `5|e|b|a`): the chapter opening and §1's opening were one group. The opening of §3 and 3.1 were one group. Each part now has its own head.
- **第 4 章** (`6|c`, `6|d|c`, `6|e|b`, `6|g|b`, `6|g|d|c`): heads that also covered the next subsection (2.1 into 2.2, 3.1 into 3.2, 5.1 into 5.2) were trimmed to their own subsection. A Link to exercise 18 (the operator-norm metric) left `6|g|b` and now stands in the §5 opening (`6|g|a`), where the operator norm is defined.
- **第 5 章** (`7|c`, `7|e|b`, `7|e|c|a`, `7|e|c|b`, `7|f|a`, `7|f|b|a`, `7|f|c|a`): heads were trimmed to their own subsection. The head titled 第 59 组：主要估计的证明 now reads 主要估计的证明 (`7|e|c|b`).
- **第 6 章** (`8|c|a`, `8|d|b`, `8|d|d`, `8|e|a`, `8|f|b`, `8|g|a`, `8|g|e|a`, `8|h|a`, `8|h|b`): the chapter opening and §1 were one group. Run-in headings of §2 and subsections of §3 to §6 shared heads with their neighbours. Each head now covers one division. The §6* head (`8|h|a`) claimed §6.1 in its source line. It now names §6*, and its §6.1 sentence points at 6.1 (`8|h|b`).
- **第 7 章** (`9|b`, `9|d|a`, `9|d|b|a`, `9|e|a`, `9|f|a`, `9|g`): the chapter opening stood at the head of the whole chapter. It is now 第 7 章引论 (`9|b`), and its Link to "第 6 章的抽象测度理论" was corrected from the chapter 6 problems to chapter 6. The heads of §2 and its first example (Cantor 集) were separated. The exercises head (`9|g`) lost the digest title "第 108 组：5 习题…" and an internal file path in its index line.

**Footnote 9 of 第 5 章** (`7|e|c|b|b`) was moved. It is printed at the top of §4* only because of the page layout. Its text and its rests-on Link belong to the proof of the main estimate in §3 (`7|e|c|b`), so it is now a Side branch of that Card. Its source line still says §5.4, which is where the book prints it.

### Sentences the moves made false

Links follow moves, so most text stayed true. All 707 Idea Cards (with the new summaries) were read again after the moves, and three kinds of false sentence were corrected:

- Twelve Links that named a whole chapter but pointed to the chapter's old head, which is now the chapter's opening. Examples are "本卷建立的测度论基础对应 [[…]]" in the preface and "本节属于第 7 章（[[…]]）". They now point to the chapter Card (`/3`, `/6`, `/8`, `/9`). Links that name a chapter's opening on purpose ("本章引论见 …") were kept.
- Six Cards that named digest groups ("上一组", "本组笔记", "本组属于"). They now say 上一部分, 本节, 本小节 or 本卡. The exercise and problem Cards keep "本组收录 …", which reads as "this set collects …".
- In seven summaries, the `在全书中的位置：` line names the division's opening ("上接本章引论 …", "4* Dirichlet 原理的开篇"). Those Links were filled in after the demotes, so that they reach the opening Card and not the new summary.

137 Links from other divisions point to a section's old head, which now opens that section (for example "另见 [[…]]" in the exercises, and the structure Card's group list). They were kept. The Card they reach is inside the section they name, so the sentences are still true.

### Calls that could go the other way

- **Units beside their introducing note.** The digest filed all of a chapter's units under the chapter's first group. They now stand in the division where the book states them, beside the note that first links them. The alternative is one block of units per section, after the section's notes, which keeps units together but separates each unit from the note that explains it.
- **The Theory Card stands first in each chapter**, before the opening and the sections. It states the chapter's whole theory and links its units, so it reads as a second summary of the chapter. The alternative is to put it after the sections as a review.
- **Summaries at every level with subdivisions**, including run-in levels (for example 3.1 有界变差函数 with its two run-in parts, and 4.1 调和函数). The alternative is summaries only for chapters and numbered sections, which leaves 12 small divisions without one Card that speaks for them.
- **Footnote 9 moved to the proof it annotates.** The rule "within a division, the source's order rules" would keep it at the top of §4*. It was moved because its content, its stated source ("承接上一节 §5.3 末尾…") and its rests-on Link all belong to §3.
- **Divisions without their own opening.** The openings of 第 2 章 §1 and 第 6 章 §3 have no Cards of their own in the digest. §1's opening sentences are in 第一阶段 (`4|c|a`), and §3 starts directly with 3.1. In 第 6 章 §4, 相互奇异 is a run-in part of 4.2 and stays inside 4.2's head.
- **The structure Card and the notation Card are top Cards** (`/10` and `/11`), before the Term and Cited lists, as in the Rudin pass. Both describe the whole book.

### Mechanics

- Before the moves, the Term list and the Cited list were parked as Side branches of `/1` (22,009 Link rewrites in one batch of 6 s), so that later moves did not rewrite every Term macro.
- Each chapter was organized in the parked position. Its group Cards were moved `side_of` the chapter's head, its units were filed, and the chapter was parked as a Side branch of `/1`. 8 ops files (one per chapter and the introduction) ran in batches of at most 64 items, each previewed lean and committed only when complete with no broken Link.
- The 39 summaries were drafted by four agents (effort medium) from briefs that listed each division's heads, notes and units, with the drafting rules in a task file. Every draft was checked by script: every Link address exists, every summary has `小节索引：` (with every subdivision's head), `在全书中的位置：` and `来源：`, and every Term macro in a trim comes from the Card's old text.
- `leads.mjs` ran on the parked chapters (13.6 min for 39 entries). Because the chapters were parked, no demote touched the top line, and no MCP fallback was needed. Then the chapters, the structure Card, the notation Card, the Term list and the Cited list were moved back with `after`, one per batch (3 to 6 s each).
- `leads.mjs` now leaves Term names of one character out of the linking of new text (`skills/zt-literature-organize/scripts/leads.mjs`). In this book that is 谱, which matched inside 频谱 and 谱定理. `term-relink.ps1` links such Terms by its own rules.

### Gates

| Gate | Result |
|---|---|
| `check.mjs` against the baseline snapshot | no fault; 4,650 → 4,687 Cards (the 37 summaries) |
| `zt-check --tree stein2005real` | no fault |
| `list_broken_links` (agent Workspace) | 0 broken Links in this tree |
| draft validation | 39 of 39 summaries and 47 of 47 trims pass |
| outline walk against the division list | all 39 divisions with subdivisions hold every subdivision in the book's order; each chapter's only other Side branch is its Theory Card |
| `term-relink.ps1` | 14 Cards changed, 31 Term links added, 0 refused |
| `term-relink.ps1 -PlanOnly` (second plan) | 0 Cards changed |

Stage 2 (`zt-model-illustrate`) was not run. It applies only to formal economics models, and this book's Model Cards are math units.
