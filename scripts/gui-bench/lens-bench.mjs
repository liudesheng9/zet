// Lens benchmark (#246): for every tree in a graph or tree answer, the largest Map lens over any
// focus and the focus that gives it. It runs the GUI's own layout module, so it measures what the
// Map would draw. It exits 1 when any lens is above the bound.
//
//   node lens-bench.mjs <graph.json | tree.json> [--bound 400] [--layout <layout.js>] [--every <n>]
//
// `graph.json` is a saved `/api/graph` answer (`{nodes}`). A saved `/api/tree` answer can contain
// `{root, cards}` or a station projection (`{tree, coordinates, connections}`).
// `--every n` measures every n-th Card of each tree instead of every Card.

import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

function parseArgs(argv) {
  const out = { file: null, bound: 400, layout: resolve(dirname(fileURLToPath(import.meta.url)), '../../src/gui/layout.js'), every: 1 };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === '--bound') out.bound = Number(argv[++i]);
    else if (arg === '--layout') out.layout = resolve(argv[++i]);
    else if (arg === '--every') out.every = Math.max(1, Number(argv[++i]));
    else if (!out.file) out.file = arg;
    else throw new Error(`unexpected argument ${arg}`);
  }
  if (!out.file) throw new Error('usage: node lens-bench.mjs <graph.json|tree.json> [--bound 400] [--layout <layout.js>] [--every <n>]');
  return out;
}

const args = parseArgs(process.argv.slice(2));
const L = createRequire(import.meta.url)(args.layout);
const answer = JSON.parse(readFileSync(args.file, 'utf8'));

function measureLens(outline, stationProjection = false) {
  const started = performance.now();
  let worst = { size: 0, focus: null };
  let measured = 0;
  outline.order.forEach((focus, i) => {
    if (i % args.every) return;
    measured += 1;
    const size = L.focusLens(outline, focus, {}).nodes.length;
    if (size > worst.size) worst = { size, focus };
  });
  const wholeView = L.focusLens(outline, outline.root, { expandAll: true });
  const metrics = {
    measured, lens: worst.size, at: worst.focus, whole: wholeView.nodes.length,
    ms: Math.round(performance.now() - started),
  };
  if (!stationProjection) return metrics;

  const rootView = L.focusLens(outline, outline.root, {});
  const to = new Map(wholeView.nodes.map((n) => [n.address, { x: n.x, y: n.y, w: n.w, h: n.h }]));
  const from = new Map(rootView.nodes.map((n) => [n.address, { x: n.x, y: n.y, w: n.w, h: n.h }]));
  for (const n of wholeView.nodes) {
    if (from.has(n.address)) continue;
    let at = n.kind === 'bundle' ? n.parent : outline.up.get(n.address);
    while (at != null && !from.has(at)) at = outline.up.get(at);
    const origin = at != null ? from.get(at) : null;
    if (origin) from.set(n.address, { x: origin.x, y: origin.y, w: n.w, h: n.h });
  }
  const rect = L.worldRect({ x: 0, y: 0, k: 1 }, 1400, 1000);
  const { snap } = L.glidePlan(from, to, rect);
  const destVisible = L.visible(wholeView.nodes, rect, 700).size;
  return { ...metrics, destVisible, snap };
}

const rows = [];
if (Array.isArray(answer.coordinates)) {
  const started = performance.now();
  const outline = L.coordinateOutline(answer.coordinates, null, answer.connections || []);
  const outlineMs = Number((performance.now() - started).toFixed(2));
  if (outline.order.length) {
    rows.push({ tree: answer.tree, cards: answer.coordinates.length, outlineMs, ...measureLens(outline, true) });
  }
} else {
  const trees = new Map();
  for (const node of answer.nodes || answer.cards) {
    if (!trees.has(node.tree)) trees.set(node.tree, []);
    trees.get(node.tree).push(node);
  }
  for (const [tree, cards] of trees) {
    const root = cards.find((card) => card.edge === 'root');
    const outline = L.outline(cards, root && root.address);
    rows.push({ tree, cards: cards.length, ...measureLens(outline) });
  }
}
rows.sort((a, b) => b.lens - a.lens);
const over = rows.filter((row) => row.lens > args.bound);
console.log(JSON.stringify({ bound: args.bound, ok: over.length === 0, trees: rows }));
process.exit(over.length ? 1 : 0);
