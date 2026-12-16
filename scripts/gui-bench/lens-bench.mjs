// Lens benchmark (#246): for every tree in a graph or tree answer, the largest Map lens over any
// focus and the focus that gives it. It runs the GUI's own layout module, so it measures what the
// Map would draw. It exits 1 when any lens is above the bound.
//
//   node lens-bench.mjs <graph.json | tree.json> [--bound 400] [--layout <layout.js>] [--every <n>]
//
// `graph.json` is a saved `/api/graph` answer (`{nodes}`). A saved `/api/tree` answer can contain
// Card summaries, Coordinate rows, or a station projection (`{tree, coordinates, connections}`).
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

function measureLens(outline, stationProjection = false, nativeAddresses = null) {
  // The coordinate outline already prefers the filing Coordinate, then the first occurrence.
  const byHome = outline.byHome ?? new Map([...outline.card.keys()].map((address) => [address, address]));
  // Station connections belong to specific Coordinates. Card Links use filing addresses.
  const addressOf = (key) => stationProjection ? key : (outline.card.get(key)?.homeAddress ?? key);
  const homeKey = (address) => stationProjection ? address : (byHome.get(address) ?? address);
  const localInbound = new Map();
  const nativeInbound = new Map();
  const partsByHead = new Map();
  for (const [key, summary] of outline.card) {
    if (summary.coordinate?.status === 'missing') continue;
    const source = addressOf(key);
    if (summary.head != null) {
      if (!partsByHead.has(summary.head)) partsByHead.set(summary.head, new Set());
      partsByHead.get(summary.head).add(source);
    }
    if (homeKey(source) !== key) continue;
    const native = nativeAddresses?.has(source);
    for (const target of summary.links || []) {
      const address = addressOf(target);
      if (!localInbound.has(address)) localInbound.set(address, new Set());
      localInbound.get(address).add(source);
      if (native) {
        if (!nativeInbound.has(address)) nativeInbound.set(address, new Set());
        nativeInbound.get(address).add(source);
      }
    }
  }

  const started = performance.now();
  let worst = { size: 0, focus: null };
  let measured = 0;
  outline.order.forEach((focus, i) => {
    if (i % args.every) return;
    measured += 1;
    const focusSummary = outline.card.get(focus);
    const focusAddress = addressOf(focus);
    const inTree = (key) => outline.card.has(key) && key !== focus;
    const ownParts = focusSummary.type === 'model' && !focusSummary.facet ? partsByHead.get(focusAddress) : null;
    const outbound = [...new Set((focusSummary.links || []).map(addressOf)
      .filter((address) => !ownParts?.has(address)).map(homeKey)
      .filter((key) => inTree(key) && outline.card.get(key).coordinate?.status !== 'missing'))];
    const inboundIndex = !stationProjection && nativeAddresses?.has(focusAddress) ? nativeInbound : localInbound;
    const sources = focusSummary.coordinate?.status === 'missing' ? null : inboundIndex.get(focusAddress);
    const inbound = sources?.size <= 16 ? [...sources].map(homeKey).filter(inTree) : [];
    const preferred = homeKey(focusAddress);
    const summaryOf = (at) => {
      const summary = outline.card.get(at);
      if (preferred === focus || at === focus || !summary?.links?.includes(preferred)) return summary;
      const retarget = (key) => key === preferred ? focus : key;
      return { ...summary, links: summary.links.map(retarget),
        kinds: Object.fromEntries(Object.entries(summary.kinds || {}).map(([key, kind]) => [retarget(key), kind])),
        ordinary_and_term: (summary.ordinary_and_term || []).map(retarget),
        term_use_targets: (summary.term_use_targets || []).map(retarget) };
    };
    const arcs = L.focusEdges(summaryOf, focus, outbound, inbound, false);
    const size = L.focusLens(outline, focus, { links: arcs.lens }).nodes.length;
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
  const cards = Array.isArray(answer.cards) ? answer.cards : null;
  const coordinateCards = answer.coordinate_cards;
  const hasSummaries = cards !== null || (coordinateCards && typeof coordinateCards === 'object');
  const summaries = hasSummaries
    ? new Map([...Object.values(coordinateCards || {}), ...(cards || [])].map((card) => [card.address, card]))
    : null;
  const stationProjection = summaries === null;
  const nativeAddresses = stationProjection ? null : new Set((cards || []).map((card) => card.address));
  if (nativeAddresses) {
    for (const row of answer.coordinates) {
      const home = answer.homes?.[row.home_tree_id];
      if (row.home_address != null && (row.is_filing || row.home_tree_key === answer.tree
        || (home?.key ?? home?.tree_key) === answer.tree)) {
        nativeAddresses.add(row.home_address);
      }
    }
  }
  const outline = L.coordinateOutline(answer.coordinates, summaries, answer.connections || []);
  const outlineMs = Number((performance.now() - started).toFixed(2));
  if (outline.order.length) {
    rows.push({ tree: answer.tree, cards: answer.coordinates.length, outlineMs, ...measureLens(outline, stationProjection, nativeAddresses) });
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
