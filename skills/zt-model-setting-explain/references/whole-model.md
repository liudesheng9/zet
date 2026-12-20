# The whole model: Claude's explanation cards for every model of a tree

Owner: Xingtong Chen

Use this when the user wants every model of a paper or book explained: the intuition of each model and the meaning of its critical equations, results and estimates. The setting pass of `SKILL.md` covers one formal model's setting part only. Both passes write the same 解读 card, so a tree may have both. Worked record: the ten economics papers of 2026-12-19. Example cards are beside this file: `01-model.md` (直觉), `06-separating.md` and `07-minority.md` (an equation), `10-necessary.md` (a statement without a display equation).

## The two cards

Both are Idea Cards with no facet, leaves, and the last Side successors of their parent. Both carry the card styles **Claude 解读** (a lightbulb seal) and **Claude 解读 · 纸面** (a tinted face with a right bar). The styles say: this is Claude's reading, not the source's text. Never bind them to a card that states the source.

**直觉 card**, one per Model Card, filed under the Model Card. Title `直觉：<the insight in one sentence>`. No display equation. A lead of 1–3 sentences (the question in plain words, then the answer), then exactly these sections in this order:

1. `**核心机制**`: prose. Who faces which trade-off, which forces pull against each other, why the result comes out. For an empirical model: what moves, what it is compared with, why the comparison answers the question.
2. `**推理链条**` (formal, concept) or `**识别思路**` (empirical): 3–6 numbered steps from the premises to the results, each with a Link to the part that does the step.
3. `**一个例子**`: a small number example or an everyday case. Use the source's numbers, or mark your own with （自设数字）. Compute every number.
4. `**结论靠什么成立**`: which assumptions carry the conclusion, and what changes without each.
5. `**怎样读这个模型**`: what to look at first and the most likely misreading.

**解读 card**, one per critical equation, result, specification or estimate, filed under the part that states it. Title `解读 <label>：<claim>`. The claim says what it means in one sentence. The format is that of `SKILL.md`:

1. a lead paragraph
2. `**式子**` with one display copied verbatim from the parent and a line `出处：[[<parent>]] 的…。`; when the parent states no display equation, `**陈述**` instead (the statement in your own words, with its numbers) and the same 出处 line
3. `**逐项读法**`: each term, what it is, its unit, sign and timing; for an estimate, the coefficient, its standard error, the unit and the sample
4. `**怎样得出**`, `**为什么…**` or `**经济含义**` (one or more, plus optional sections)
5. `**在模型中的作用**`, last

The last line of every card: `来源：本卡是 Claude 的解读，原文见 [[<key>]] 第 N 节（…）。`

## What must have a card

`explain-model.mjs survey` prints the list; `lint` and `check` enforce it.

- Every model: one 直觉 card.
- Formal: every 结果, 基准, 均衡定义, 判据; every 设定, 定义 and 假设 that states a display equation.
- Empirical: the baseline 规格, one identifying 假设, and one estimate or result per chapter. Add a card for another 规格 only when it changes the source of variation or the question, not when it adds a control.
- Concept: every 机制, and every 设定 with a display equation.
- Skip a part only for a reason in `skips.json` ({address: reason}): it restates an equation already explained (name the card), or it is bookkeeping a reader sees at sight. 推导, 论证, 符号表, 数据, 变量表 and 局限 parts take no card.

When a part states several equations, explain the one a reader must understand, and read the others inline. Write a second card for the same part only when it states two separate critical equations.

## How to write

- Add understanding. Do not repeat the part's own 直觉, 为什么 or 解读 lines: say what they leave out. Good additions: the two forces behind a sign; why a ratio is the right quantity; which group is at the margin; what an exponent or an elasticity does at 0, 1 and infinity; a number worked through; what a coefficient means in everyday units; what would make the result fail; how this result differs from a neighbouring model's.
- Read the sibling cards first: the part's chapter, derivation, example and limits, and the other models of the paper. Link the ones you build on.
- Faithful. Every statement follows from the model's cards or from a calculation you did. Mark an inference that the source does not make with （按模型推得）. Mark invented numbers with （自设数字）. Never invent an estimate, a page or a claim of the authors. Where the cards note a misprint, follow the corrected form.
- An estimate is read with its uncertainty, and a correlation is never called a cause unless the design supports it.
- Plain Chinese, short sentences, one idea each. Prefer 说 “第 II 组读书的代价只有一半” to “第 II 组具有较低的边际信号成本”. No filler, no praise of the model.
- One display only; all other mathematics inline with `$…$`. No list mark may open a line inside `$$`.
- 500–1,100 characters for a 解读 card, 700–1,400 for a 直觉 card.
- Link words: see "Links and their kind words" in `SKILL.md`. In short: 依据 [[…]] only to a card the reader has met; a later card as `…，见 [[…]]`; no 反例, 反驳, 扩展, 推广, 放宽, 依赖, 基于, 用到, 代入 in a sentence with a Link to a later card. A Link sentence says why the card is linked.
- Write a term in plain words. The `[[label@address]]` Term links are added later by `zt-digest term-link`.

## Procedure

1. `node scripts/explain-model.mjs survey <key> --out <dir>`: the list, and one Markdown file per model with all its part bodies. Read each file in full before you write its cards.
2. Write one draft per card in `<draftDir>` (`01-….md`, `02-….md`, in reading order): `parent: <address>`, a blank line, `# <title>`, the body. Link an earlier draft's card as `[[@<file name without .md>]]`.
3. `node scripts/explain-model.mjs lint <draftDir>` until it reports 0 faults.
4. Back up the box, then `node scripts/explain-model.mjs apply <draftDir>`: it creates the cards, binds both styles and records the addresses in `applied.json`. To change a card later, edit the draft and run `apply` again.
5. `node scripts/explain-model.mjs check <key> --skips <draftDir>/skips.json`: 0 faults. `check` sees more than `lint`: 批评 or 质疑 in a sentence with a Link reads as `objects`, and 代入 or 依赖 before a Link to a later card reads as a premise. Then the model's other checks (`check-settings`, `check-model`, `check-network`, `zt-check --model --charts`, `zt-check --tree`) give the results they gave before.

A large book is split over several writers, each with its own models and its own draft folder: every command takes `--heads <Model Card,Model Card,…>` and then reads, writes and checks only those models. Two writers never hold the same model.
6. `zt-digest term-link -Step relink -CitationKey <key>`, then `-PlanOnly` reports no change.
7. Record the pass in `docs/model-passes/<key>.md`.
