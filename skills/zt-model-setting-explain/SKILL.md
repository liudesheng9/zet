---
name: zt-model-setting-explain
description: "Explain the critical equations and conditions of one ZET formal (level 2) economic model's setting part, given the address of its Model Card (for example aghion1990creative/2|a|b): one explanation card per equation (one display equation, copied verbatim from the setting card that states it), each filed as a Side successor of that setting card, after its own Side branches; a fixed card format (lead, **式子** with an 出处 line, **逐项读法**, **怎样得出** / **为什么这样写** / **经济含义**, optional sections, **在模型中的作用**, 来源); a selection rule that fits any field (production, preferences, constraints, laws of motion, beliefs, value functions, first-order and pricing conditions, arbitrage and free entry, incentive and participation constraints, equilibrium maps, planner criteria, regularity assumptions, special cases). Scripted with scripts/explain.mjs survey | check. Also explains every model of a whole paper or book (formal, empirical and concept; references/whole-model.md, scripts/explain-model.mjs survey | lint | apply | check): one 直觉 card per model and one 解读 card per critical equation, result, specification and estimate, marked with the card styles Claude 解读 (lightbulb seal) and Claude 解读 · 纸面. Use when the user wants the intuition of models or papers, intuition cards, a model's settings, setting equations, assumptions or conditions explained, interpreted, read term by term, made understandable, or wants explanation cards under the setting cards of a model. Runs after zt-model-settings (and zt-model-restructure, zt-model-illustrate if they run)."
---

# Explain a model's setting equations

Owner: Xingtong Chen

Input: the **address of the Model Card** of a formal (level 2) model, written `<head>` below. Output: explanation cards that let a reader understand the critical equations of the model's setting part one at a time: what each term is, where the equation comes from, what it says about the economy, and where the model uses it.

The setting part is the setting card `S` (normally `<head>|a`, `get_model`'s `build.setting`) with every card in its Side branches, as `zt-model-settings` leaves it. Run that skill first when the model has no clean setting part (`check-settings.mjs` exit 0). Tool mechanics are in the `zt` skill. Worked record: `aghion1990creative/2|a|b`, 16 explanation cards (2026-11-29, `docs/model-passes/aghion1990creative.md`).

**The whole model or the whole paper.** When the user wants the intuition of models, or the results and estimates explained as well as the settings, read [references/whole-model.md](references/whole-model.md): it adds the 直觉 card of a model, the coverage rule for formal, empirical and concept models, the card styles that mark Claude's own reading, and a draft-lint-apply script. The rules below hold there too.

## The place (fixed)

The structure is fixed, and `scripts/explain.mjs check` refuses any other:

- **One explanation card explains one equation.** It shows exactly one display equation (`one`). A setting card that states no display equation can have one explanation, which opens with **陈述** instead of **式子** and holds no display. A displayed condition counts as one equation: an assumption's inequality, a complementary-slackness system that the source writes as one display, a definition such as $K(z,\gamma)\equiv\gamma v/z$.
- **The equation lives in the parent.** The explanation card is a **Side successor of the setting-part card whose body states that equation** (`place`), and its display is copied verbatim from that card (`match`). The setting card itself, a sub-setting, an assumption card, a criterion or equilibrium-definition card can all be parents. The notation card (`符号表与读法`) never is.
- **After the parent's own branches.** Create the card with `create_successor` (`kind: side`, no `before`), so it takes the next free letter after the parent's settings (`order`). No setting address moves, and the `zt-model-settings` placement (`S|a` is the notation card) stays true.
- **A leaf.** An explanation card has no successors (`place`), and one parent has at most one explanation per equation (`duplicate`).
- **An Idea Card, never a Model part.** Type `idea`, no facet. A facet would make it a setting-part member, and `check-settings.mjs` would refuse it as `inside`. The title opens with `解读` (`stray`, `title`).

Never edit the setting cards themselves in this pass; the explanation sits beside the statement it explains.

## What to explain

Run `node scripts/explain.mjs survey <head>`. It lists every setting-part card with its display equations, marks the ones an explanation card already covers, and writes all setting-part bodies to one Markdown file to read (the path is printed; a whole `get_model` reply is too large to read inline). Read every setting card in full before choosing.

Explain an equation when a reader must understand it to follow the model's argument. These classes recur across fields; each one, where the model has it, is a candidate:

| Class | Examples | What the explanation must make clear |
| --- | --- | --- |
| Technology and production | production function, cost ladder, matching function, gravity equation, CES aggregator | what is produced from what, where returns diminish, which parameter carries productivity or innovation |
| Preferences and objective | utility, discounting, CRRA, social welfare function | what is valued, curvature, what the parameter means for behaviour |
| Constraints and laws of motion | budget, resource constraint, capital accumulation, state transition, Markov chain, learning by doing | what is scarce, what moves the state, in which time unit |
| Information and beliefs | signals, Bayes' rule, priors, beliefs off path | who knows what when, and how beliefs update |
| Value functions | Bellman equation, asset value, patent value | required return = flow payoff + expected capital gain; the discount rate and every hazard in it |
| Optimality and pricing | first-order condition, pricing rule, best response, Euler equation | marginal benefit = marginal cost, which side is which; the markup; what makes it unique |
| Arbitrage and entry | free entry, zero profit, no-arbitrage, research arbitrage, Kuhn–Tucker conditions | the two uses compared, when the corner applies, which timing (today's cost, tomorrow's prize) |
| Incentives and participation | IC, IR, limited liability, Nash bargaining | what deviation is ruled out, which constraint binds |
| Equilibrium objects | equilibrium map, fixed point, difference equation, market-clearing system | how it is assembled from the pieces above, its direction (forward or backward), its slope and why |
| Planner criterion | planner Bellman, welfare objective | what the planner counts that private agents do not, item by item |
| Regularity assumptions | concavity, single crossing, Inada or boundary limits, convexity of a cost | the object it restricts, what it rules out (a counterexample in words), what it buys (existence, uniqueness, monotonicity, invertibility), a function that satisfies it |
| Special cases | Cobb–Douglas, linear, two-state, symmetric case | the quantities that become constant or closed form, and where the model uses the special case |

Skip: the notation card; a bookkeeping identity a reader reads at sight (labour market clearing $x+n=N$, an aggregate that only sums symmetric sectors); an intermediate step that the next display completes (explain the completed form, for example (2.16) and not (2.15)); a restatement of an equation already explained. Report every skipped equation with its reason (`check` lists them as `advice uncovered`, which is a list to judge, not a fault).

## The card format

Write in the language of the model's cards (Chinese for the digested books). The skeleton is fixed (`format`); the optional middle sections carry what this equation needs.

```markdown
# 解读 (2.17)：专利价值以利率加创造性破坏率贴现利润流

<1–3 sentences: what this equation does in the model, and why it is critical.>

**式子**
$$<the display, copied verbatim from the parent, with its \tag>$$
出处：[[<parent>]] 第 N 条。          （或：的假设 / 的判据 / 的均衡定义）

**逐项读法**
- <each term or symbol group: what it is, its unit, its sign, its timing>

**怎样得出**                    （a derived equation: the steps from the model's own premises）
**为什么这样写**                （a primitive or an assumption: why this functional form or condition）

**经济含义**
<the mechanism: what moves what, in which direction, and why it matters for the model's question>

**<optional sections>**         （例子 / <special case>情形 / 与…对照 / 它带来什么 / 本假设不说什么 / 为什么 <object> 递减 …）

**在模型中的作用**
- <each place the model uses it: the chapter or setting card, with what it does there>，见 [[…]]。

来源：[[<citation key>]] §<section>
```

Rules the check reads: a lead paragraph before **式子**; **式子** first, holding the display and an `出处：` line that links the parent; a **逐项读法** section; at least one section named **怎样得出**, **为什么…** or **经济含义**; **在模型中的作用** last; a `来源：` line at the end. Title: `解读 <label>：<claim>`, the label being the equation number `(2.17)`, the assumption `假设 A.1`, or the object `平均研发成本 K(z,γ)`, and the claim one sentence that states what the equation says.

## How to write each card

- **One display, every other step inline.** A derivation step, a special-case value or a limit goes in prose with `$…$`. Never add a second `$$` display, even a short one.
- **Derive only from the model's premises.** Each step of **怎样得出** uses a setting or an earlier explanation; cite a premise with `依据 [[…]]`. Check every derived expression (differentiate, take the expectation, substitute the special case) before you write it, and state nothing the model's cards do not state or imply. Note a source misprint where the setting card notes it.
- **Interpret, do not restate.** The setting card already states the equation and its 直觉 lines. The explanation reads it term by term, shows the mechanism and the timing, says what the sign or the direction depends on, and names the economic force (creative destruction, business stealing, consumption smoothing…). For an assumption, give what it rules out and what it buys.
- **Connect across cards.** Say which later results use the equation and how, and link earlier explanation cards for the pieces it is built from. A reader should be able to go from the primitives to the equilibrium map through the explanation cards alone.
- **Links and their kind words.** zt reads a relation word before a Link in the same sentence as the Link's kind:
  - a premise: `依据 [[…]]` (rests-on) to the parent, an earlier setting or an earlier explanation card;
  - a downstream use: `…，见 [[…]]` with **no** rests-on word (依赖, 依据, 基于, 用到, 代入, 取自, 沿用, 承接…) anywhere before it in the sentence. "把本式代入 (2.18)…，见 [[d]]" announces that the explanation rests on `d`: write 写进 or 放进 instead (`kind`);
  - never 扩展, 推广, 放宽, 拓展 (relaxes) or 反驳 (objects) in a sentence with a Link: "消费平滑扩展中…，见 [[g]]" reads as relaxes. Name the block instead: "在 §5 的消费平滑设定中" (`kind`);
  - 对照, 相比 (contrasts) and 对应 (corresponds) only when the comparison is meant.
- **Links only to existing Cards.** A Link to an address that does not exist yet is refused. Write the cards in reading order (parents in the setting part's order, equations in each parent's order), so a card links only earlier explanation cards; mention a later sibling in words.
- **Link sentences carry a reason** of at least 8 characters (zt rule L2), and a result is named by its content, not only by its label: "[[2|b]] 把这一点证明为映射 $G$ 严格递减", not "这就是 [[2|b]] 的引理 1" (rules L2, R20).
- **Edits.** `edit_card` takes `body` (the body alone); its `base` is the stored `text` of the Card (title and reverse-link block included), not the body. Replacing text in a script: pass a function to `String.replace`, because `$$` in a replacement string becomes one `$`.

## Procedure

1. `node scripts/explain.mjs survey <head>`: read the printed list and the Markdown file of all setting-part bodies.
2. Choose the equations (the table above). Write the list: equation, parent card, class; and the skipped equations with reasons.
3. For each equation, in reading order: write the card in the format, `create_successor` at the parent with `kind: side`, `type: idea`, no facet, no `before`. Fix each error the write returns; read each warning and fix the Link wording it names.
4. `node scripts/explain.mjs check <head>`: fix every fault (exit 0).
5. The model's other checks still pass: `node ~/.claude/skills/zt-model-settings/scripts/check-settings.mjs <head>`, `node ~/.claude/skills/zt-model-restructure/scripts/check-model.mjs <head>` and `check-network.mjs <head>`.
6. Record the pass in `docs/model-passes/<key>.md` (cards, equations, skipped equations with reasons, check results) and report the same to the user, with the card address of each explanation.

When `zt-model-settings` moves a setting card later, its explanation cards move with it as its subtree. When it splits or rewrites a setting card, run `check` again: `match` names each explanation whose equation left its parent.

## The checker

`scripts/explain.mjs` (with `explain.test.mjs`; `zt.mjs` is the shared `zt-digest call` helper):

- `survey <head> [--out <file.md>]`: each setting-part card, its display equations (label from `\tag`), and the explanation card covering each; the bodies of the setting part to one file.
- `check <head> [--json]`: the faults `place`, `type`, `stray`, `title`, `one`, `match`, `order`, `format`, `kind`, `duplicate`, and the advice `uncovered`. Exit 0 when there is no fault.

Tests: `node --test skills/zt-model-setting-explain/scripts/explain.test.mjs` (from `E:\zet`).
