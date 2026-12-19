Owner: Xingtong Chen

# The chart kit for model figures

The figures in Model Cards and setting cards are ```chart fences (see [the GUI wiki](wiki/gui.md), "Write a chart in a Card"). The `zt-model-illustrate` skill builds them with a chart kit: `C:\Users\chenx\.claude\skills\zt-model-illustrate\scripts\kit\`. Its guide is `KIT.md` in the same skill folder. This page records why the kit exists, what it uses, and how it fits the chart frame.

## Why

The earlier helper (`draw.mjs`) placed every box, label and arrow by hand coordinates. An agent had to guess text widths and route arrows itself, and the box-wide geometry check of 2026-12-08 found a fault in 598 of the 1,278 live charts: 762 overlapping texts, 381 lines through a text, 102 texts cut by a box edge and 52 clipped texts. Many charts also had text below 9 px (1,560 such texts).

## What the kit uses

- **ELK Layered** (elkjs) lays out boxes and arrows: layers, crossing minimisation, orthogonal routing, edge labels, ranks and groups.
- **MathJax 4** turns TeX in svg text into paths at build time. The chart frame typesets only HTML text with KaTeX, and it cannot typeset inside an svg.
- **d3-scale, d3-shape, d3-hierarchy** give ticks, curves, bar bands and tidy game trees.
- **d3-axis** (with d3-selection, on an `@xmldom` document) draws every x and y axis (`axis.mjs`, see "Formal axes").
- **Chromium** (Playwright's build, driven by puppeteer-core) measures every string in the frame's own font stack, and renders each finished chart for a geometry check.

## How it fits the chart frame

The GUI serves a chart as a sandboxed page with no subresources (`src/gui/chart-frame.js`). The kit therefore inlines everything. MathJax glyphs are `<defs>` paths inside each svg. A small view-time script, also inline, adds the interactive features:

- hovering a node lights its causes and effects;
- a parameter slider and a play button redraw curves, points and read-outs;
- 上一步 / 下一步 walk the stages of a game or a sequence.

The printed state always shows the whole figure, and the script obeys `prefers-reduced-motion`. Colours are the frame's `--zt-*` tokens, so figures work in both themes. The chart lint (`lint.mjs` in the skill, mirrored by `zt-check --charts`) applies unchanged.

## Checks

- `scripts/preview.mjs <module>`: lint and geometry check of a module's figures before a write, in light and dark, each part alone.
- `scripts/qa-box.mjs [--key <citation key>]`: the same geometry check on live charts, read-only.

- `scripts/port-targets.mjs <module> --out <port folder>`: proves that a rebuilt module keeps every card link (`data-zt`) of the live charts it replaces, read-only.

The first model rebuilt with the kit is `grossman2002integration/2|a` (13 figures, 2026-12-08).

## SVG only

Since 2026-12-09 a model figure is SVG only (owner's decision). Everything a reader sees is svg drawn by the kit: boxes, arrows, curves, panel grids (`panels()`), tables (`table()`), note and legend lines (`notes()`, `legend()`) and headings (`heading()`); every formula in them is MathJax paths. The only HTML in a chart is the frame the kit writes: the part sections (the sheet's tabs), the caption, the slider and step controls, and the layout wrappers `row()` / `column()`, which hold no text. The skill lint refuses any other HTML element or loose HTML text (rule `svg-only`), so `preview.mjs` and `apply.mjs` stop a module that still writes HTML. `zt-check --charts` (0.25.0) checks the same rule, so every chart on the box, inside a formal model or not, is held to it.

The first SVG-only model is `hart1995firms/2|c` (2026-12-09), which is also the skill's worked example.

The conversion to SVG only added these blocks and options, each from a piece several agents had drawn by hand:

- `chain()`: boxes joined by operators or arrows (an identity G − C = F, an order of moves, numbered voters, a row of tools with some struck out).
- `split()`: bars cut into parts of set widths on one shared scale, with under-labels on leader lines and dashed `marks` (a 50 % threshold).
- `table()` cells `{text, tone, bold, zt, fill}` and toned head cells (a coloured matrix of outcomes, ✓ / ✗ in colour, a cell that opens its own Card).
- `notes()`: `align: 'center'` (each plain line, or a legend as one block), `bold`, and an inset so a leading italic formula is not cut.
- `row()`: a cell holding a plot with sliders is as wide as the plot, so the sliders wrap under it and a side column stays beside it.
- Line breaking: closing punctuation after a formula moves to the next line with the formula.

## Formal axes

Since 2026-12-19 (owner's decision) every chart with an x axis and a y axis is drawn on formal d3 axes; before that, `plot()` and `bars()` drew two bare lines. `scripts/kit/axis.mjs` builds each axis with d3-axis: the domain line with its outer ticks, labelled major ticks, unlabelled minor ticks, and light gridlines. The x title is centred under its axis and the y title runs along its axis. MathJax typesets every tick label and title.

The scale says what the source gives. A numeric axis shows numbers. An axis of named values shows those values. An axis that is 示意 (`ticks: []`) is graduated without numbers and ends in an arrowhead, so the chart never prints a number the source does not give. `bars()` refuses a chart that does not say whether its heights are the source's values or 示意.

Two checks hold the standard: `axis-label` (each axis is named) and `axis-form` (two bare lines meeting at a corner are a fault, labelled or not, and so is the same pair drawn as one L-shaped path without an arrowhead). Both are in the skill lint and in `zt-check --charts` (0.27.0). `scripts/rerender.mjs` renders every module against the current kit without a write, for use after a kit change. `scripts/write-axes.mjs` then writes the changed axis charts to the box. It replaces only a chart whose click targets and caption stay the same.

## Graph options added during the rollout

The rollout to all formal models (2026-12-08/09) met layouts that ELK alone did not draw well. The kit's `graph()` gained these options, each recorded in `KIT.md`, "Notes from the rollout":

- `inRank: true` on an edge: an arrow between two boxes of one rank. It is left out of the layout and drawn straight between the two placed boxes, or round the outside if a box is in the way. An opposite pair is drawn side by side. A label on it widens only the gaps beside its own two boxes (ELK `spacing.individual`).
- `arrow: false` on an edge: a line with no arrowhead, for a relation that is not a cause (independence, a cut, a strict-exogeneity line).
- `edgeLabels: 'tail' | 'head'` on the graph (`labelAt` on one edge): ELK adds no layer for the label, so boxes of one rank stay in one column; the kit puts the label beside the edge's longest straight run.
- `width` on a node: a text width for one box, so one long box does not force narrow text on every other box.
- A feedback edge is dashed unless `dash: false`. An edge from a box to itself draws a self-loop.
- Column headings and number-line labels at the figure edge are pulled inside the figure.

## How the rollout runs

Every chart inside a formal model is rebuilt; charts outside formal models are left alone. The procedure is `PORT.md` in the skill folder. A porting agent prepares one job (`scripts/port-prep.mjs`), writes one module per model, and proves it with `preview.mjs` (0 faults), a dry run of `apply.mjs`, and `port-targets.mjs` (all links kept). It never writes to the box. A plotted number must be stated by the card or the book's cards; otherwise the shape is drawn as 示意. The main session then writes the modules in serial batches with `scripts/port-write.mjs`, which runs the dry run, the write, `qa-box.mjs --head` and `zt-check --model --charts` for each model and prints one line per model. The job list and its states are `rollout/jobs.json` and `rollout/jobs-status.json`.

State on 2026-12-09: all 56 jobs (213 formal models) are ported. 186 models are written to the box, with 0 write errors, 0 geometry faults and 0 lint faults (the only `CHECK` lines are the math units' cards without a figure, as before the rollout). The last 27 models of the final batch (from `klette2004innovating/3|a` on) were not written when the batch process stopped; they are held to be written once, in the SVG-only form. 164 of the 214 kit modules still hold HTML blocks and must be rebuilt with the svg blocks before they are run again. Backups: `D:\zt\backups\zt-before-formal-kit-illustrate.sqlite3`, `…-formal-kit-batch4.sqlite3`, `…-svg-only-pilot.sqlite3`.

SVG-only conversion, 2026-12-09: 33 agent jobs (`CONVERT.md`, `rollout/svg-jobs.json`) rebuilt the 163 modules that held HTML, 1,139 charts, each with 0 preview faults, a clean dry run and all card links kept. All 163 were written, the 16 held models among them, with 0 write errors; with the pilot and the 11 held Rudin units, 175 models were written in SVG-only form. The writes ran with `port-write.mjs --fast` (the write lints and guards itself; `zt-check --model --charts` after each; the geometry check once over the box at the end), in parallel streams. The box now holds 1,208 charts inside formal models; none of them fails `svg-only`, and the box-wide geometry check (`qa-box.mjs`, after the writes) finds no fault in any of them. Its 30 faulty charts (of 1,276) are all outside formal models: the chapter dependency maps of the Rudin and Stein units (small text) and a few charts of math units and concept models (a line through text, clipped). The 40 charts outside formal models that still held HTML were converted the same day (owner, "Yes, convert them"): 18 chapter dependency maps of the Rudin and Stein theory cards, 17 cards in concept and empirical models, and 5 idea cards in `brandimarti2026reorganizing/5|d`. Backup before these writes: `D:\zt\backups\zt-before-svg-convert-write.sqlite3`.

The chapter maps were 4,600 px wide at most and drawn at card width, with text at about 5 px. They are redrawn with the new kit block `layers()` (one band per level, units wrapped in rows, the cites kept for the hover trace) by `scripts/chapter-map.mjs`, and the math digest's own map (`zt-digest` 0.67.1, `math/text.rs`) now writes the same banded form in svg only, so a new math book needs no conversion. Of the other 22, 14 kept their hand-drawn svg, with the HTML around it redrawn as kit blocks (heading, notes, table, caption). The slider chart `guzman2020state/2|a|a|1` was rebuilt with `plot()`, and the 8 charts whose svgs had geometry faults (lines through labels, clipped labels, unlabelled axes) were redrawn with the kit by four agents. `zt-check` 0.25.0 adds `svg-only` and no longer asks a theory card's map for the Model Card figure's three parts. The box now holds no chart that fails `svg-only`. Backup before these writes: `D:\zt\backups\zt-before-svg-nonformal.sqlite3`.

The same day the last 8 charts with a geometry fault (a line through a label: `ebrill2001modern/11|c|a|a|2|a`, `hart1995firms/1|b|a|1|a`, `atkinson2015lectures/21|d|b|a|a|1|a|a` and five Rudin unit charts in chapters 7 and 8) were redrawn with the kit, again by four agents. The box-wide geometry check (`qa-box.mjs`) now finds 0 faulty charts of 1,276, and every chart passes `svg-only`.

Formal axes on the whole box, 2026-12-19: every chart that plots an x axis against a y axis is redrawn on the d3 axes. The first scan found 513 Cards with axes of two bare lines; it now finds 0. A second pass by eye found planes whose axes cross in the middle, signed bars, and hand-written charts that no corner rule can see. These 24 charts were redrawn too. The box holds 1,444 charts, 644 of them with formal axes. Edgeworth boxes, number lines, tables, vector drawings and the oblique three-axis view of `mascolell1995microeconomic/6|f|f|a|b|a|b` are not x/y plots and keep their form. Charts of Cards outside a formal model now have modules: `loose-axis-charts.mjs`, `loose-plane-charts.mjs` and `loose-box-charts.mjs` (no `head`). The eight chapter maps of `stein2011functional` still fail `svg-math` and `svg-tex`, as before this work.
