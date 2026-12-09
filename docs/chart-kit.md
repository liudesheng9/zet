Owner: Xingtong Chen

# The chart kit for model figures

The figures in Model Cards and setting cards are ```chart fences (see [the GUI wiki](wiki/gui.md), "Write a chart in a Card"). The `zt-model-illustrate` skill builds them with a chart kit: `C:\Users\chenx\.claude\skills\zt-model-illustrate\scripts\kit\`. Its guide is `KIT.md` in the same skill folder. This page records why the kit exists, what it uses, and how it fits the chart frame.

## Why

The earlier helper (`draw.mjs`) placed every box, label and arrow by hand coordinates. An agent had to guess text widths and route arrows itself, and the box-wide geometry check of 2026-12-08 found a fault in 598 of the 1,278 live charts: 762 overlapping texts, 381 lines through a text, 102 texts cut by a box edge and 52 clipped texts. Many charts also had text below 9 px (1,560 such texts).

## What the kit uses

- **ELK Layered** (elkjs) lays out boxes and arrows: layers, crossing minimisation, orthogonal routing, edge labels, ranks and groups.
- **MathJax 4** turns TeX in svg text into paths at build time. The chart frame typesets only HTML text with KaTeX, and it cannot typeset inside an svg.
- **d3-scale, d3-shape, d3-hierarchy** give ticks, curves, bar bands and tidy game trees.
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

The first model rebuilt with the kit is `grossman2002integration/2|a` (13 figures, 2026-12-08).
