# Post-Digest Passes Report: `stein2011functional`

- Owner: Xingtong Chen
- Book: Elias M. Stein and Rami Shakarchi, *Functional Analysis: Introduction to Further Topics in Analysis* (Princeton Lectures in Analysis IV, 2011), digested by `zt-math-digest`

## Stage 1: Literature organize (`zt-literature-organize`), 2026-12-13

The owner asked for this run (`/zt-literature-organize`). The request was to organize the newly digested functional analysis book in the same detail as the two earlier mathematics trees, `rudin1976principles` and `stein2005real` (reports in this folder), and to follow the book's own structure. The pass ran on the live box (`D:\zt`), and the tree was not locked. The backup is `D:\zt\backups\zt-before-stein2011functional-organize.sqlite3` (integrity ok).

### Source structure

The book opens with a preface in two parts: the foreword to the four-volume series (2002, with a note of May 2011) and the preface to Book IV. Then come eight chapters: 第 1 章 $L^p$ 空间与巴拿赫空间, 第 2 章 调和分析中的 $L^p$ 空间, 第 3 章 分布：广义函数, 第 4 章 Baire 纲定理的应用, 第 5 章 概率论初步, 第 6 章 布朗运动导引, 第 7 章 多复变一瞥, 第 8 章 傅里叶分析中的振荡积分. Each chapter has an untitled opening, numbered sections and numbered subsections (for example 第 5 章 §1.1–§1.8 and §2.1–§2.6, 第 8 章 §7.1–§7.6). Two chapters have an appendix section: 第 1 章 §7 附录：$C(X)$ 的对偶空间 and 第 7 章 §8 附录：上半空间. Each chapter closes with its exercises (习题) and its problems (问题); 第 3 章 has 习题 as §4 and 问题 as §5, 第 8 章 as §9 and §10. The book has no Parts and no run-in headings. The preface and the eight chapters are therefore the top line. Sections and subsections nest below them as Side branches.

The division list was written from `D:\zt-digest\stein2011functional\sections\index.md` (s01–s129), the headings of every section file, and the table of contents in `back-matter.zh.md`.

### Shape

The digest left 47 group Cards on the top line after the preface (`/2`–`/48`), one for each digest group, followed by the Term list (`/49`) and the Cited list (`/50`). Each chapter's first group held the chapter's math units (408 units in all, 8 of them Theory Cards, as Side branches). Many groups held a chapter opening together with its first section, or the end of one section together with the next one or two. The tree now has this top line:

| Top Card | Division | Cards |
|---|---|---:|
| `/1` | 前言 (series foreword and Book IV preface) | 6 |
| `/2` | 第 1 章 $L^p$ 空间与巴拿赫空间 | 518 |
| `/3` | 第 2 章 调和分析中的 $L^p$ 空间 | 343 |
| `/4` | 第 3 章 分布：广义函数 | 554 |
| `/5` | 第 4 章 Baire 纲定理的应用 | 435 |
| `/6` | 第 5 章 概率论初步 | 635 |
| `/7` | 第 6 章 布朗运动导引 | 457 |
| `/8` | 第 7 章 多复变一瞥 | 508 |
| `/9` | 第 8 章 傅里叶分析中的振荡积分 | 874 |
| `/10` | 全书论证结构 (the digest's structure Card) | 1 |
| `/11` | 符号表 (80 symbols) | 1 |
| `/12` | 术语表 | 682 |
| `/13` | 参考文献 | 62 |

The preface (`/1`) is a summary of the whole front matter. Its two Side branches are the series foreword (`1|d`, with its Direct chain and its example Card `1|d|a`) and the Book IV preface (`1|q`).

Each chapter opens on a summary Card that gives the chapter's question, its path through the sections, and its conclusion. Then come `小节索引：`, `在全书中的位置：` and the source line. Under the summary, the chapter's Side branches come in this order, as in `stein2005real`:

1. The chapter's Theory Card (`X|a`).
2. The chapter's opening (`X|b`), retitled 第 N 章引论, with its own Direct chain (the digest's other opening notes) and its own Side notes.
3. The sections, in the book's order. Every section and subsection has a head Card in its place, and every math unit is a Side branch of the first note of its division that links it (else of the previous note or the head).
4. The exercises and the problems. Each is a Direct chain of one Card per exercise or problem, as the digest wrote them.

Every division with subdivisions opens on a summary Card, at every level: the preface, the 8 chapters and 24 sections, 33 in all. 19 heads already stood for their whole division (the preface and 18 digest group Cards that covered most of one section), so they were rewritten in place. 14 heads were demoted: a new summary Card took the head's place, and the old head now opens the part it really covered. The 14 new summary Cards are `/2`–`/9` (the chapters, whose old heads became 第 N 章引论), `3|f` (第 2 章 §4), `4|d` (第 3 章 §2), `5|e` (第 4 章 §3), `5|f` (第 4 章 §4), `7|g` (第 6 章 §5) and `9|g` (第 8 章 §5). Each demoted section head is titled `<section>（开篇）`.

One Card was created that is not a summary. 第 6 章 §5.3 强 Markov 性的其他形式 had no note of its own in the digest (its four units were filed under the §5.1 group). The new head `7|g|d` names §5.3, links its units (定理 5.4, 定理 5.5 and their parts) and the chapter's problems. The tree had 5,062 Cards before the pass (574 Idea, 3,744 Model, 682 Term, 62 Cited) and has 5,077 now. The difference is the 14 new summaries and the §5.3 head.

The root Card's index lists the preface and the eight chapters with their main claims. Then it names the structure Card (`/10`), the notation Card (`/11`), the source documents, the Term list (`/12`) and the Cited list (`/13`).

### Crossers and how they were settled

A crosser is a digest group Card that held parts of two or more divisions. Its head Card went to the division whose content it holds most, and its other Cards went to their own divisions. 29 group Cards became the head of one division only, and were trimmed: the sentences about their own division were kept with every Link and Term macro, the sentences about other divisions were removed or replaced by one pointer sentence with a Link to that division, every mention of digest groups (第 N 组, 本组, 上一组) was reworded, and the source line now names the division. They are:

- **第 1 章**: `2|c|bc` (1.2 $L^p$ 的完备性), `2|i|e` (7.3 一个延拓), `2|k` (9 问题).
- **第 2 章**: `3|e|e` (3.3 定理 3.2 的证明), `3|i` (7 习题).
- **第 3 章**: `4|c|bd` (1.3 分布的支撑), `4|d|b` (2.1 希尔伯特变换与 pv(1/x)), `4|d|d` (2.3 基本解), `4|f` (4 习题).
- **第 4 章**: `5|f|b` (4.1 Grothendieck 定理), `5|h` (6 习题).
- **第 5 章**: `6|c|bn` (1.3), `6|c|br` (1.7 随机傅里叶级数), `6|d|f` (2.5 取值于 $\mathbb{R}^d$ 的随机变量), `6|f` (4 问题).
- **第 6 章**: `7|c` (1 框架), `7|e` (3 布朗运动的构造), `7|g|b` (5.1 停时与 Blumenthal 零一律), `7|h` (6 狄利克雷问题的解).
- **第 7 章**: `8|c` (1 基本性质), `8|f` (4 边界版本), `8|i` (7 逼近与延拓定理), `8|k` (9 习题).
- **第 8 章**: `9|c` (1 一个例子), `9|e` (3 曲面承载测度的 Fourier 变换), `9|h|e` (6.3 非齐次 Schrödinger 方程), `9|i|g` (7.5 几乎正交和), `9|j|f` (8.5 一个求和公式), `9|k` (9 习题).

Each chapter opening and its first section were one digest group in every chapter. The opening notes became 第 N 章引论 with their Direct chain, and the first section got its own head. A footnote Card of 第 8 章 §1 (filed under the chapter opening) moved into §1.

### False sentences

Links follow moves, so most text stayed true. All Idea Cards were read again by script after the moves, and two kinds of false sentence were corrected:

- 40 Links in 36 Cards reached an old group Card that now heads one subsection, while the sentence names another division. Examples: "第 1 章习题 12" reached 7.3 (the old group held §7.3 and the exercises), "第 5 章习题 1" reached §2.5, "第 2 章极大定理" reached 3.3, "第 4 节的平均算子" reached §3, "开始第 2 章" reached §2. Each now reaches the Card the sentence names (the exercise Card, the section summary, the subsection head or the chapter).
- In the eight chapter summaries, the index lines of the opening and the Theory Card were put in the tree's order (Theory Card first).

Links from other Cards that reach a section's old head, where the sentence names that section or a list of Cards ("另见 …"), were kept. The structure Card (`/10`) keeps its digest-group list, as in `stein2005real`: each line links a Card that is still inside the part the line describes.

### Calls that could go the other way

- **The Theory Card stands first in each chapter**, before the opening, as in `stein2005real`.
- **Group Cards as heads.** A group Card that covered most of one section became that section's summary (rewritten), and one that covered the end of one subsection and the next became the head of the subsection it covered first (for example `3|e|e` for 3.3, `9|e` for §3). The alternative is the later subsection, or a new head Card for every subsection.
- **One new head Card** for 第 6 章 §5.3, which had no note of its own. The alternative is to file its units under §5.2.
- **Exercises and problems stay one Card each in a Direct chain**, with the chain's first Card as the division's head where the digest wrote no set Card (第 1 章 习题 starts on 习题 1, 第 3 章 问题 on 习题 5.1).
- **The preface is one top Card** with the series foreword and the Book IV preface as its Side branches, as in `stein2005real`.

### Method

- The move plan was built by script from the division list, the source lines of every note and unit, and a table of the 47 group Cards' roles; reading settled the notes without a usable source line. It had 692 operations. A coverage check showed that every Card of the old groups is moved or rides with a moved Card.
- The tree is too large for one batch per chapter at the head of the top line, so it was parked: the Term and Cited lists, then each chapter from 第 8 章 to 第 1 章, were built as Side branches of `/1` (22 batches, each previewed with 0 breaking Links). The summaries were applied while parked (`leads.mjs`, 33 entries), and then the chapters, the structure Card, the notation Card, the Term list and the Cited list were moved back with `after`, one per batch (15 to 22 s each).
- The 33 summaries and 29 trims were drafted by eight agents (effort medium), one per chapter, from briefs that listed each division's heads, notes and units and the raw text of every Idea Card, with the drafting rules in a task file. Every draft was checked by script: every Link address exists, every summary has `小节索引：` (with every subdivision's head and no other), `在全书中的位置：` (with the previous and next divisions) and a final `来源：` line, no text names digest groups, and every Term macro in a trim comes from the Card's old text. The preface summary was written by hand.

### Gates

| Gate | Result |
|---|---|
| `check.mjs` against the baseline snapshot | no fault; 5,062 → 5,077 Cards (14 summaries and the §5.3 head) |
| `zt-check --tree stein2011functional` | no fault (also after the Term relink) |
| `list_broken_links` (agent Workspace) | 0 broken Links in this tree |
| draft validation | 32 of 32 summaries and 29 of 29 trims pass |
| outline walk | all 33 summaries hold exactly the subdivisions their `小节索引：` lists, in the book's order |
| `term-relink.ps1` | 23 Cards changed, 60 Term links added, 0 refused |
| `term-relink.ps1 -PlanOnly` (second plan) | 0 Cards changed |

Stage 2 (`zt-model-illustrate`) was not run. It applies only to formal economics models, and this book's Model Cards are math units.
