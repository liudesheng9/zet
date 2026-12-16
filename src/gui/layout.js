/* zt gui layout — pure, DOM-free geometry for the Map and the Constellation.
 *
 * Both views read a tree as an outline. A Card's outline children are the runs of its
 * Side successors (a run is a Card and its chain of Direct successors); a tree root's
 * outline children are its own Direct run. So outline depth counts letter segments in
 * the address, and the Direct successors of a Card are its outline siblings.
 *
 * The views re-layout on each move of the Pointer without a simulation.
 */
(function (root, factory) {
  const api = factory();
  if (typeof module === 'object' && module.exports) module.exports = api;
  else root.ZtLayout = api;
})(typeof self !== 'undefined' ? self : this, () => {
  'use strict';

  /** The rank of a Side successor's letter label: a=1, z=26, aa=27. */
  const sideRank = (address) => {
    const label = address.slice(address.lastIndexOf('|') + 1);
    return [...label].reduce((acc, ch) => acc * 26 + ch.charCodeAt(0) - 96, 0);
  };

  /**
   * Build the outline of one tree from Card summaries (`address`, `parent`, `edge`).
   * Returns { root, card, kids, up, depth, size, order, prefixSize, kidIndex } where `kids` lists outline
   * children in reading order, `up` is the outline parent, and `size` counts a Card's
   * outline descendants.
   */
  function outline(cards, rootAddress) {
    const card = new Map(cards.map((c) => [c.address, c]));
    const direct = new Map();
    const sides = new Map();
    for (const c of cards) {
      if (!c.parent || !card.has(c.parent)) continue;
      if (c.edge === 'side') {
        if (!sides.has(c.parent)) sides.set(c.parent, []);
        sides.get(c.parent).push(c.address);
      } else direct.set(c.parent, c.address);
    }
    for (const list of sides.values()) list.sort((a, b) => sideRank(a) - sideRank(b));
    const run = (start) => {
      const list = [];
      for (let at = start; at; at = direct.get(at)) list.push(at);
      return list;
    };
    const kids = new Map();
    const up = new Map();
    const depth = new Map();
    const order = [];
    const root = rootAddress && card.has(rootAddress) ? rootAddress : cards[0] && cards[0].address;
    const visit = (address, d, parent) => {
      depth.set(address, d);
      up.set(address, parent);
      order.push(address);
      const children = (card.get(address).edge === 'root' || address === root
        ? (direct.has(address) ? run(direct.get(address)) : [])
        : (sides.get(address) || []).flatMap(run)).filter((child) => !depth.has(child));
      kids.set(address, children);
      for (const child of children) visit(child, d + 1, address);
    };
    // Anything the address rules cannot reach (malformed input) hangs off the root.
    if (root) visit(root, 0, null);
    for (const c of cards) {
      if (depth.has(c.address)) continue;
      kids.get(root).push(c.address);
      visit(c.address, 1, root);
    }
    const size = new Map();
    const prefixSize = new Map();
    const kidIndex = new Map();
    for (let i = order.length - 1; i >= 0; i -= 1) {
      const address = order[i];
      const prefix = indexKids(kids.get(address), size, kidIndex);
      prefixSize.set(address, prefix);
      size.set(address, prefix[prefix.length - 1]);
    }
    const structure = structureRanges(card);
    const tree = { root, card, kids, up, depth, size, order, prefixSize, kidIndex, structureRanges: structure };
    lensIndexes.set(tree, { prefixSize, kidIndex, structure });
    return tree;
  }

  const coordinateId = (row) => row?.coord_id || row?.placement_id;
  const coordinateParent = (row) => row.parent_coord_id ?? row.parent_id ?? null;
  const coordinateSlot = (row) => row.slot ?? (row.edge === 'side' ? sideRank(row.coord) : 0);

  function appendIndex(index, key, value) {
    if (!index.has(key)) index.set(key, []);
    index.get(key).push(value);
  }

  // Keep the station reading order used by the legacy page as input to structureRanges.
  // Side branches come before the next Direct successor, except at the tree root.
  function coordinateStructureOrder(root, byCoordId, directOf, sidesOf) {
    const order = new Set();
    const stack = root == null ? [] : [root];
    while (stack.length) {
      const id = stack.pop();
      if (order.has(id)) continue;
      order.add(id);
      const direct = directOf.get(id);
      if (id !== root && direct != null) stack.push(direct);
      const sides = sidesOf.get(id) || [];
      for (let i = sides.length - 1; i >= 0; i -= 1) stack.push(sides[i]);
      if (id === root && direct != null) stack.push(direct);
    }
    for (const id of byCoordId.keys()) order.add(id);
    return order;
  }

  function coordinateOutlineShape(root, structureOrder, byCoordId, directOf, sidesOf) {
    const kids = new Map();
    const up = new Map();
    const depth = new Map();
    const order = [];
    const visit = (start, parent) => {
      up.set(start, parent);
      const stack = [start];
      while (stack.length) {
        const id = stack.pop();
        depth.set(id, (depth.get(up.get(id)) ?? -1) + 1);
        order.push(id);
        const children = [];
        kids.set(id, children);
        const starts = id === root || byCoordId.get(id).edge === 'root'
          ? [directOf.get(id)] : sidesOf.get(id) || [];
        for (const first of starts) {
          for (let child = first; child != null && !up.has(child); child = directOf.get(child)) {
            up.set(child, id);
            children.push(child);
          }
        }
        for (let i = children.length - 1; i >= 0; i -= 1) stack.push(children[i]);
      }
    };
    if (root != null) visit(root, null);
    for (const id of structureOrder) {
      if (up.has(id)) continue;
      kids.get(root).push(id);
      visit(id, root);
    }
    return { order, kids, up, depth };
  }

  function coordinateConnections(connections, byCoordId) {
    const incidentEdges = new Map();
    const outgoing = new Map();
    const incoming = new Map();
    const addNeighbor = (index, id, neighbor) => {
      if (!index.has(id)) index.set(id, new Set());
      index.get(id).add(neighbor);
    };
    const link = (from, to) => {
      addNeighbor(outgoing, from, to);
      addNeighbor(incoming, to, from);
    };
    for (const edge of connections || []) {
      const from = edge.from_coord_id || edge.from_placement_id || coordinateId(edge.from) || edge.from;
      const to = edge.to_coord_id || edge.to_placement_id || coordinateId(edge.to) || edge.to;
      if (from === to || !byCoordId.has(from) || !byCoordId.has(to)) continue;
      appendIndex(incidentEdges, from, edge);
      appendIndex(incidentEdges, to, edge);
      link(from, to);
      if (edge.direction !== 'directed') link(to, from);
    }
    return { incidentEdges, outgoing, incoming };
  }

  /** Build the Map outline and occurrence indexes using stable Coordinate IDs. */
  function coordinateOutline(rows, summaries, connections) {
    const byCoordId = new Map();
    let root;
    for (const row of rows) {
      const id = coordinateId(row);
      if (!id) continue;
      byCoordId.set(id, row);
      if (row.edge === 'root') root ??= id;
    }
    root ??= byCoordId.keys().next().value;
    const byCoord = new Map();
    const directOf = new Map();
    const sidesOf = new Map();
    const repeatCount = new Map();
    const coordinatesByCard = new Map();
    const filingByCardId = new Map();
    for (const [id, row] of byCoordId) {
      byCoord.set(row.coord, id);
      if (row.home_address != null) appendIndex(coordinatesByCard, row.home_address, row);
      if (row.card_id) {
        repeatCount.set(row.card_id, (repeatCount.get(row.card_id) || 0) + 1);
        if (row.is_filing) filingByCardId.set(row.card_id, id);
      }
      const parent = coordinateParent(row);
      if (parent == null) continue;
      if (row.edge === 'direct') directOf.set(parent, id);
      if (row.edge === 'side') appendIndex(sidesOf, parent, id);
    }
    for (const sides of sidesOf.values()) {
      sides.sort((a, b) => coordinateSlot(byCoordId.get(a)) - coordinateSlot(byCoordId.get(b)));
    }

    const structureOrder = coordinateStructureOrder(root, byCoordId, directOf, sidesOf);
    const { order, kids, up, depth } = coordinateOutlineShape(root, structureOrder, byCoordId, directOf, sidesOf);
    const byHome = new Map(); // Home address to the preferred Coordinate ID.
    for (const id of order) {
      const row = byCoordId.get(id);
      const home = row.home_address;
      if (row.status === 'missing' || home == null) continue;
      if (row.is_filing === true || !byHome.has(home)) byHome.set(home, id);
    }
    const { incidentEdges, outgoing, incoming } = coordinateConnections(connections, byCoordId);
    const resolveTarget = (address) => byHome.get(address) ?? address;
    const stationProjection = summaries == null;
    const card = new Map();
    for (const id of structureOrder) {
      const row = byCoordId.get(id);
      const missing = row.status === 'missing';
      const summary = missing ? undefined : summaries?.get(row.home_address);
      const {
        facet = row.facet ?? null, emphasis = row.emphasis ?? null,
        level = row.level ?? null, form = row.form ?? null,
      } = summary || {};
      const repeats = repeatCount.get(row.card_id) ?? 1;
      const node = {
        type: row.type || 'idea', excerpt: row.excerpt || '',
        ...summary,
        facet, emphasis, level, form,
        title: summary?.title ?? (row.title || row.home_address || ''),
        address: row.coord, homeAddress: row.home_address, parent: coordinateParent(row),
        edge: row.edge, slot: coordinateSlot(row),
        coordinate: stationProjection ? row : { ...row, repeatCount: repeats },
        links: stationProjection && !missing ? [...(outgoing.get(id) || [])] : (summary?.links || []).map(resolveTarget),
        inbound: stationProjection ? incoming.get(id)?.size ?? 0 : summary?.inbound ?? 0,
        kinds: Object.fromEntries(Object.entries(summary?.kinds || {}).map(([at, kind]) => [resolveTarget(at), kind])),
        term_use_targets: (summary?.term_use_targets || []).map(resolveTarget),
        ordinary_and_term: (summary?.ordinary_and_term || []).map(resolveTarget),
      };
      if (stationProjection) {
        node.station = {
          ...row, id, home: row.home_address, cardId: row.card_id, role: row.home_role ?? row.role,
          origin: row.edge === 'root' ? 'root' : row.origin || 'mount', status: row.status || 'live',
          places: row.places ?? repeats, repeatCount: repeats, isFiling: Boolean(row.is_filing),
        };
      }
      card.set(id, node);
    }

    const size = new Map();
    const prefixSize = new Map();
    const kidIndex = new Map();
    for (let i = order.length - 1; i >= 0; i -= 1) {
      const id = order[i];
      const prefix = indexKids(kids.get(id), size, kidIndex);
      prefixSize.set(id, prefix);
      size.set(id, prefix[prefix.length - 1]);
    }
    const structure = structureRanges(card);
    const tree = {
      root, card, kids, up, depth, size, order, prefixSize, kidIndex, structureRanges: structure,
      byCoordId, byCoord, byHome, coordinatesByCard, filingByCardId, directOf, sidesOf, repeatCount, incidentEdges,
    };
    lensIndexes.set(tree, { prefixSize, kidIndex, structure });
    return tree;
  }

  function indexKids(kids, size, kidIndex) {
    const prefix = [0];
    for (let i = 0; i < kids.length; i += 1) {
      kidIndex.set(kids[i], i);
      prefix.push(prefix[i] + 1 + size.get(kids[i]));
    }
    return prefix;
  }

  const lensIndexes = new WeakMap();

  // A range in structure order lets the lens test ancestry across a folded Direct run.
  // The structure uses each Card's raw parent, which can be its outline sibling.
  function structureRanges(cards) {
    const children = new Map();
    const roots = [];
    for (const [address, card] of cards) {
      if (!cards.has(card.parent)) {
        roots.push(address);
        continue;
      }
      if (!children.has(card.parent)) children.set(card.parent, []);
      children.get(card.parent).push(address);
    }
    const ranges = new Map();
    const stack = roots;
    while (stack.length) {
      const address = stack[stack.length - 1];
      const range = ranges.get(address);
      if (range) {
        range.end = ranges.size;
        stack.pop();
      } else {
        ranges.set(address, { start: ranges.size, end: 0 });
        for (const child of children.get(address) || []) stack.push(child);
      }
    }
    return ranges;
  }

  /** The outline path from the root down to `address`, inclusive. */
  function pathTo(tree, address) {
    const path = [];
    for (let at = address; at != null; at = tree.up.get(at)) path.push(at);
    return path.reverse();
  }

  // Sizes of the three levels of detail. A focus Card is pulled out of the drawer, near
  // Cards stand up in it, and slips show only their top edge.
  const LOD = {
    focus: { w: 304, h: 136 },
    near: { w: 236, h: 76 },
    slip: { w: 236, h: 30 },
  };
  const GAP_Y = { focus: 16, near: 12, slip: 6, bundle: 6 };
  const GUTTER = 56;
  // A bundle of slips the window leaves out: one slip's width, a little thicker than a slip.
  LOD.bundle = { w: 236, h: 38 };

  // The sibling window (#238, D1): a list of more than WINDOW_CAP outline children shows its anchor,
  // WINDOW_RADIUS siblings on each side of it, and its first and last child; every other run of
  // the list lies folded in a bundle. A short list shows whole, as it always did.
  const WINDOW_CAP = 30;
  const WINDOW_RADIUS = 8;

  /** The indices of a list of `n` that the window around `anchor` shows. */
  function windowOf(n, anchor) {
    const span = 2 * WINDOW_RADIUS + 1;
    const start = Math.max(0, Math.min(Math.max(0, anchor) - WINDOW_RADIUS, n - span));
    const keep = new Set([0, n - 1]);
    for (let i = start; i < Math.min(n, start + span); i += 1) keep.add(i);
    return keep;
  }

  /**
   * The Map's focus lens. Given the outline, the Pointer, and the Pointer's in-tree Links,
   * decide which Cards are shown, at what level of detail, and where.
   *
   * Shown: the path from the root to the focus, every outline child of each Card on that
   * path (so the top level and the focus's siblings are always visible), the focus's
   * grandchildren, and the focus's in-tree Link targets with their own paths. Everything
   * else is folded into a "+N" count on its nearest shown ancestor.
   *
   * Returns the nodes, edges, bounds and `shownCount` (the number of Cards outside bundles).
   */
  function focusLens(tree, focus, options = {}) {
    const { links = [], expandAll = false, windows = {} } = options;
    if (!tree.card.has(focus)) focus = tree.root;
    // A rekeyed outline can reuse these indexes on later moves of the Pointer.
    let indexes = lensIndexes.get(tree);
    if (!indexes) {
      const indexed = tree.prefixSize && tree.kidIndex;
      indexes = {
        prefixSize: indexed ? tree.prefixSize : new Map(),
        kidIndex: indexed ? tree.kidIndex : new Map(),
        structure: tree.structureRanges || structureRanges(tree.card),
      };
      lensIndexes.set(tree, indexes);
    }
    const { prefixSize, kidIndex, structure } = indexes;
    const prefixOf = (parent) => {
      if (!prefixSize.has(parent)) prefixSize.set(parent, indexKids(tree.kids.get(parent), tree.size, kidIndex));
      return prefixSize.get(parent);
    };
    const indexOf = (parent, child) => {
      if (tree.up.get(child) !== parent) return -1;
      if (!kidIndex.has(child)) prefixOf(parent);
      return kidIndex.get(child) ?? tree.kids.get(parent).indexOf(child);
    };
    const shown = new Set();
    const path = pathTo(tree, focus);
    const onPath = new Set(path);
    // The lists the lens lays out: parent -> { keep, anchor }, where `keep` is the window's index
    // set, or null for a list short enough to show whole. A list is anchored on its child on the
    // path, else on its first child, unless `windows` names an anchor (a riffled bundle).
    const listed = new Map();
    const showKids = (parent, onward) => {
      if (listed.has(parent)) return;
      const kids = tree.kids.get(parent);
      let keep = null;
      let anchor = 0;
      if (kids.length > WINDOW_CAP) {
        const asked = windows[parent];
        anchor = Number.isInteger(asked) ? asked : Math.max(0, indexOf(parent, onward));
        keep = windowOf(kids.length, anchor);
      }
      listed.set(parent, { keep, anchor });
      if (keep) {
        for (const i of keep) shown.add(kids[i]);
      } else {
        for (const kid of kids) shown.add(kid);
      }
    };
    path.forEach((at, i) => {
      shown.add(at);
      showKids(at, path[i + 1]);
    });
    // Set iteration visits the children added by showKids, so expansion reaches every visible branch.
    if (expandAll) for (const address of shown) showKids(address, null);
    // Grandchildren too, unless the children alone already fill the lens.
    if (tree.kids.get(focus).length <= 14) {
      for (const kid of tree.kids.get(focus)) showKids(kid, null);
    }
    const linked = new Set(links.filter((address) => tree.card.has(address) && address !== focus));
    for (const address of linked) {
      for (let at = address; at != null && !shown.has(at); at = tree.up.get(at)) shown.add(at);
    }

    // Level of detail: the focus; its parent, path, children, and neighbours in its run
    // stand up as near Cards; the rest of what is shown lies as slips.
    const parent = tree.up.get(focus);
    const siblings = parent != null ? tree.kids.get(parent) : [];
    const at = parent == null ? -1 : indexOf(parent, focus);
    const near = new Set(path);
    const children = tree.kids.get(focus);
    if (children.length <= 14) for (const kid of children) near.add(kid);
    if (at > 0) near.add(siblings[at - 1]);
    if (at >= 0 && at < siblings.length - 1) near.add(siblings[at + 1]);
    const lodOf = (address) => (address === focus ? 'focus' : near.has(address) ? 'near' : 'slip');

    const nodes = [];
    let shownCount = 0;
    const index = new Map();
    const columns = [];
    // The root's own run of Direct successors continues the root's column downward, as
    // Direct successors do everywhere; each level of Side successors adds a column.
    const columnOf = (address) => Math.max(0, tree.depth.get(address) - 1);
    // First pass: measure the shown Cards and collect the visible indices in partial lists.
    const shownByParent = new Map();
    for (const address of shown) {
      const c = columnOf(address);
      columns[c] = Math.max(columns[c] || 0, LOD[lodOf(address)].w);
      const up = tree.up.get(address);
      const list = listed.get(up);
      if (up != null && (!list || list.keep)) {
        if (!shownByParent.has(up)) shownByParent.set(up, []);
        shownByParent.get(up).push(indexOf(up, address));
      }
    }
    const colX = [0];
    for (let c = 1; c < columns.length; c += 1) colX[c] = colX[c - 1] + (columns[c - 1] || LOD.near.w) + GUTTER;

    // Second pass: a tidy outline. A Card's shown children start level with it in the next
    // column and stack downward; its next sibling goes below the lower of the two.
    let maxX = 0;
    const bundlesByParent = new Map();
    const place = (address, y) => {
      const lod = lodOf(address);
      const { w, h } = LOD[lod];
      const d = tree.depth.get(address);
      const kids = tree.kids.get(address);
      const list = listed.get(address);
      // A shown child is a row; in a windowed list each run of hidden children is one bundle
      // row; any other hidden child is folded into this Card's "+N".
      const rows = list && !list.keep ? kids : [];
      let folded = list ? 0 : tree.size.get(address);
      const shownIndices = shownByParent.get(address);
      if (shownIndices) {
        shownIndices.sort((a, b) => a - b);
        if (list?.keep) {
          const prefix = prefixOf(address);
          let from = 0;
          for (const i of shownIndices) {
            if (from < i) rows.push({ from, through: i - 1, cards: prefix[i] - prefix[from] });
            rows.push(kids[i]);
            from = i + 1;
          }
          if (from < kids.length) rows.push({ from, through: kids.length - 1, cards: prefix[kids.length] - prefix[from] });
        } else {
          for (const i of shownIndices) {
            const kid = kids[i];
            rows.push(kid);
            folded -= 1 + tree.size.get(kid);
          }
        }
      }
      const node = {
        address, lod, x: colX[columnOf(address)], y, w, h, depth: d, folded, up: tree.up.get(address),
        role: address === focus ? 'focus' : onPath.has(address) ? 'path' : linked.has(address) ? 'linked' : 'context',
      };
      index.set(address, node);
      nodes.push(node);
      shownCount += 1;
      maxX = Math.max(maxX, node.x + w);
      return {
        address, lod, d, kids, list, rows, next: 0, bottom: y + h,
        childY: d === 0 ? y + h + GAP_Y[lod] : y,
      };
    };
    const root = place(tree.root, 0);
    const stack = [root];
    while (stack.length) {
      const frame = stack[stack.length - 1];
      const { address, d, kids, list, rows, childY } = frame;
      if (frame.next === rows.length) {
        stack.pop();
        const parent = stack[stack.length - 1];
        if (parent) {
          parent.bottom = Math.max(parent.bottom, frame.bottom);
          parent.childY = frame.bottom + GAP_Y[frame.lod];
        }
        continue;
      }
      const row = rows[frame.next++];
      if (typeof row === 'string') {
        stack.push(place(row, childY));
        continue;
      }
      // A riffle shows the slips just behind the bundle: the window starts at a bundle below
      // the anchor and ends at a bundle above it.
      const bundle = {
        kind: 'bundle', address: `bundle:${address}:${row.from}`, parent: address, up: address,
        from: kids[row.from], through: kids[row.through], fromIndex: row.from, throughIndex: row.through,
        count: row.through - row.from + 1, cards: row.cards,
        anchor: row.from > list.anchor ? row.from + WINDOW_RADIUS : row.through - WINDOW_RADIUS,
        lod: 'bundle', role: 'context', folded: 0, depth: d + 1,
        x: colX[Math.max(0, d)], y: childY, w: LOD.bundle.w, h: LOD.bundle.h,
      };
      if (!bundlesByParent.has(address)) bundlesByParent.set(address, []);
      bundlesByParent.get(address).push(bundle);
      index.set(bundle.address, bundle);
      nodes.push(bundle);
      maxX = Math.max(maxX, bundle.x + bundle.w);
      const bundleBottom = bundle.y + bundle.h;
      frame.bottom = Math.max(frame.bottom, bundleBottom);
      frame.childY = bundleBottom + GAP_Y.bundle;
    }
    const maxY = root.bottom;

    // Structure edges follow the addresses: a Direct successor hangs below its predecessor
    // in the same column, a Side successor branches right from its Card. A Card whose
    // predecessor is folded away hangs from its outline parent instead. The address chain
    // from the root down to the focus is marked hot.
    const focusStart = structure.get(focus)?.start;
    const onChain = (address) => {
      const range = structure.get(address);
      return address === focus || (!!range && range.start <= focusStart && focusStart < range.end);
    };
    const bundleOf = (address) => {
      const parent = tree.up.get(address);
      const bundles = bundlesByParent.get(parent);
      if (!bundles) return null;
      const i = indexOf(parent, address);
      let lo = 0;
      let hi = bundles.length;
      while (lo < hi) {
        const mid = Math.floor((lo + hi) / 2);
        const bundle = bundles[mid];
        if (i < bundle.fromIndex) hi = mid;
        else if (i > bundle.throughIndex) lo = mid + 1;
        else return bundle;
      }
      return null;
    };
    // A bundle hangs where its first slip would; a Card whose predecessor lies in a bundle
    // hangs from the bundle.
    const edges = [];
    for (const node of nodes) {
      const card = tree.card.get(node.kind === 'bundle' ? node.from : node.address);
      if (card.edge === 'root') continue;
      let from = card.parent;
      if (!index.has(from)) {
        const bundle = bundleOf(from);
        from = bundle && bundle !== node ? bundle.address : node.up;
      }
      if (from == null || !index.has(from)) continue;
      const kind = card.edge === 'side' ? 'side' : 'direct';
      edges.push({
        from, to: node.address, kind,
        shape: index.get(from).x === node.x ? 'down' : 'elbow',
        hot: onChain(node.address) && onChain(from),
      });
    }
    return { nodes, index, edges, focus, bounds: { w: maxX, h: maxY }, shownCount };
  }

  /** SVG path for a structure edge between two placed Cards (see `focusLens`). */
  function edgePath(edge, p, c) {
    if (edge.shape !== 'down') return elbow(p, c);
    const x = p.x + 16;
    return `M ${x} ${p.y + p.h} V ${c.y}`;
  }

  /**
   * An elbow: out of the parent's right edge at its header line, down the gutter, and
   * into the child's left edge.
   */
  function elbow(p, c) {
    const y1 = p.y + Math.min(15, p.h / 2);
    const y2 = c.y + Math.min(15, c.h / 2);
    const gx = c.x - GUTTER / 2;
    if (Math.abs(y2 - y1) < 1) return `M ${p.x + p.w} ${y1} H ${c.x}`;
    const r = Math.min(10, Math.abs(y2 - y1) / 2, GUTTER / 4);
    return `M ${p.x + p.w} ${y1} H ${gx - r} Q ${gx} ${y1} ${gx} ${y1 + r} V ${y2 - r} Q ${gx} ${y2} ${gx + r} ${y2} H ${c.x}`;
  }

  /**
   * A Card summary's Links, split for a graph view (S16, #158; design 15.2).
   * `term_use_targets` names Term edges. `ordinary_and_term` keeps the ordinary edge for a target
   * used in both forms, including plain references. An entry in `kinds` also keeps the ordinary
   * edge for older summaries. The Term edges appear only when `showTerms` is on.
   */
  function edgeSplit(node, showTerms = false) {
    const all = (node && node.links) || [];
    const used = new Set((node && node.term_use_targets) || []);
    const mixed = new Set((node && node.ordinary_and_term) || []);
    const kinds = (node && node.kinds) || {};
    const links = all.filter((target) =>
      !used.has(target) || mixed.has(target) || Object.prototype.hasOwnProperty.call(kinds, target));
    const seenTerms = new Set();
    const terms = showTerms ? all.filter((target) => {
      if (!used.has(target) || seenTerms.has(target)) return false;
      seenTerms.add(target);
      return true;
    }) : [];
    return { links, terms };
  }

  /** Whether `node` reaches `target` with a Term use (the edge a default view leaves out). */
  const isTermEdge = (node, target) => !!(node && node.term_use_targets && node.term_use_targets.includes(target));

  /**
   * The Map's edges at its focus. `outbound` and `inbound` are the in-tree addresses the focus
   * links and is linked from; `summaryOf` gives a Card summary. `lens` is what the focus lens
   * shows, the same with Term edges on or off, so pressing the switch moves no Card; `out` and
   * `in` are the ordinary arcs; `termOut` and `termIn` the Term arcs, empty unless `showTerms`.
   * Inbound arcs are left out when more than 16 Cards link the focus (a tree root would light
   * up everything).
   */
  function focusEdges(summaryOf, focus, outbound, inbound, showTerms = false) {
    const inboundShown = inbound.length <= 16 ? inbound : [];
    const own = edgeSplit(summaryOf(focus), showTerms);
    const ownLinks = new Set(own.links);
    const ownTerms = new Set(own.terms);
    const incoming = [];
    const termIn = [];
    inboundShown.forEach((at) => {
      const summary = summaryOf(at);
      if (new Set(edgeSplit(summary).links).has(focus)) incoming.push(at);
      if (showTerms && new Set(summary?.term_use_targets || []).has(focus)) termIn.push(at);
    });
    return {
      lens: [...outbound, ...inboundShown],
      out: outbound.filter((at) => ownLinks.has(at)),
      in: incoming,
      termOut: showTerms ? outbound.filter((at) => ownTerms.has(at)) : [],
      termIn,
    };
  }

  /**
   * SVG path for a Link from the focus: an arc that leaves and enters on the right. `wider`
   * bows it further out, so a Term edge beside an ordinary one between the same Cards stays apart.
   */
  function linkArc(a, b, wider = 0) {
    const ax = a.x + a.w; const ay = a.y + a.h / 2;
    const bx = b.x + b.w; const by = b.y + b.h / 2;
    const reach = 40 + wider + Math.min(220, Math.abs(by - ay) * 0.22);
    const cx = Math.max(ax, bx) + reach;
    return `M ${ax} ${ay} C ${cx} ${ay} ${cx} ${by} ${bx} ${by}`;
  }

  /**
   * The Constellation: every tree as a radial outline (root at the centre, outline depth
   * as the radius), and the trees set around one ring, the human Workspace's first.
   * Returns { trees: [{id, x, y, r, ...}], pos: Map(address -> {x, y, depth, tree}), bundles }.
   */
  function constellation(nodes, treeInfo) {
    const byTree = new Map();
    for (const node of nodes) {
      if (!byTree.has(node.tree)) byTree.set(node.tree, []);
      byTree.get(node.tree).push(node);
    }
    const info = new Map((treeInfo || []).map((t) => [t.tree, t]));
    const ids = [...byTree.keys()].sort((a, b) => {
      const wa = (info.get(a) || {}).workspace === 'agent' ? 1 : 0;
      const wb = (info.get(b) || {}).workspace === 'agent' ? 1 : 0;
      if (wa !== wb) return wa - wb;
      const ka = (info.get(a) || {}).kind === 'literature' ? 1 : 0;
      const kb = (info.get(b) || {}).kind === 'literature' ? 1 : 0;
      if (ka !== kb) return ka - kb;
      const na = Number(a); const nb = Number(b);
      if (Number.isFinite(na) && Number.isFinite(nb)) return na - nb;
      return a < b ? -1 : a > b ? 1 : 0;
    });
    const pos = new Map();
    const trees = [];
    for (const id of ids) {
      const cards = byTree.get(id);
      const root = (info.get(id) || {}).root || (cards.find((c) => c.edge === 'root') || cards[0]).address;
      const t = outline(cards, root);
      // Leaves share the circle, so a wide level never crowds one sector.
      const leaves = new Map();
      for (let i = t.order.length - 1; i >= 0; i -= 1) {
        const address = t.order[i];
        const kids = t.kids.get(address);
        leaves.set(address, kids.length ? kids.reduce((sum, k) => sum + leaves.get(k), 0) : 1);
      }
      const maxDepth = Math.max(...t.order.map((a) => t.depth.get(a)));
      const ring = Math.max(16, Math.min(46, 7 * Math.sqrt(cards.length) / Math.max(1, maxDepth) * 1.6));
      const local = new Map();
      const spread = (address, a0, a1) => {
        const d = t.depth.get(address);
        const angle = (a0 + a1) / 2;
        local.set(address, { x: Math.cos(angle) * d * ring, y: Math.sin(angle) * d * ring, depth: d, angle });
        let start = a0;
        const total = leaves.get(address);
        for (const kid of t.kids.get(address)) {
          const span = (a1 - a0) * leaves.get(kid) / total;
          spread(kid, start, start + span);
          start += span;
        }
      };
      spread(t.root, -Math.PI / 2, Math.PI * 1.5);
      const r = Math.max(26, maxDepth * ring + 18);
      trees.push({ id, root: t.root, r, local, count: cards.length, outline: t, ...info.get(id) });
    }
    // Set the trees around a ring, each taking an arc as long as its diameter.
    const gap = 46;
    const circumference = trees.reduce((sum, t) => sum + t.r * 2 + gap, 0);
    const R = trees.length > 1 ? Math.max(circumference / (2 * Math.PI), trees[0].r + 40) : 0;
    let along = 0;
    for (const t of trees) {
      const angle = -Math.PI / 2 + ((along + t.r + gap / 2) / circumference) * Math.PI * 2;
      along += t.r * 2 + gap;
      t.x = Math.cos(angle) * R;
      t.y = Math.sin(angle) * R;
      t.angle = angle;
      for (const [address, p] of t.local) pos.set(address, { x: t.x + p.x, y: t.y + p.y, depth: p.depth, tree: t.id });
    }
    // Links between trees, bundled into one arc per pair of trees. Ordinary Links and Term uses
    // are bundled apart (S16, #158): the view draws `termBundles` only when Term edges are shown,
    // and the ring itself never depends on either.
    const bundles = new Map();
    const termBundles = new Map();
    const bundle = (into, node, target) => {
      const other = pos.get(target);
      if (!other || other.tree === node.tree) return;
      const key = node.tree < other.tree ? node.tree + '\u0000' + other.tree : other.tree + '\u0000' + node.tree;
      into.set(key, (into.get(key) || 0) + 1);
    };
    for (const node of nodes) {
      const split = edgeSplit(node, true);
      for (const target of split.links) bundle(bundles, node, target);
      for (const target of split.terms) bundle(termBundles, node, target);
    }
    const listed = (map) => [...map].map(([key, count]) => { const [a, b] = key.split('\u0000'); return { a, b, count }; });
    return { trees, pos, R, bundles: listed(bundles), termBundles: listed(termBundles) };
  }

  /** Lay out packed sky rows directly. Coordinates, depths and outline edges use row indices. */
  function constellationPacked(rows, treeInfo) {
    const n = rows.length;
    const byTreeIdx = Array.from({ length: treeInfo.length }, () => []);
    const nodeTreeIdx = new Array(n);
    const byAddress = new Map();
    const treeOrder = [];
    for (let idx = 0; idx < n; idx += 1) {
      const [treeIdx, address] = rows[idx];
      const nodeIndices = byTreeIdx[treeIdx];
      if (nodeIndices.length === 0) treeOrder.push(treeIdx);
      nodeIndices.push(idx);
      nodeTreeIdx[idx] = treeIdx;
      byAddress.set(address, idx);
    }
    treeOrder.sort((aIdx, bIdx) => {
      const left = treeInfo[aIdx];
      const right = treeInfo[bIdx];
      const wa = left.workspace === 'agent' ? 1 : 0;
      const wb = right.workspace === 'agent' ? 1 : 0;
      if (wa !== wb) return wa - wb;
      const ka = left.kind === 'literature' ? 1 : 0;
      const kb = right.kind === 'literature' ? 1 : 0;
      if (ka !== kb) return ka - kb;
      const a = left.tree;
      const b = right.tree;
      const na = Number(a);
      const nb = Number(b);
      if (Number.isFinite(na) && Number.isFinite(nb)) return na - nb;
      return a < b ? -1 : a > b ? 1 : 0;
    });

    const trees = [];
    const depth = new Array(n);
    const outlineUp = new Array(n);
    const leaves = new Array(n);
    const localX = new Array(n);
    const localY = new Array(n);
    for (const treeIdx of treeOrder) {
      const info = treeInfo[treeIdx];
      const nodeIndices = byTreeIdx[treeIdx];
      const inTree = new Set(nodeIndices);
      const namedRoot = byAddress.get(info.root);
      const rootIdx = inTree.has(namedRoot) ? namedRoot
        : (nodeIndices.find((idx) => rows[idx][3] === 'root') ?? nodeIndices[0]);
      const direct = new Map();
      const sides = new Map();
      for (const idx of nodeIndices) {
        const parentIdx = rows[idx][2];
        if (parentIdx == null || parentIdx < 0 || !inTree.has(parentIdx) || parentIdx === idx) continue;
        if (rows[idx][3] !== 'side' && !direct.has(parentIdx)) {
          direct.set(parentIdx, idx);
          continue;
        }
        // Collapsed Connection Card parentage can leave several Direct successors.
        if (!sides.has(parentIdx)) sides.set(parentIdx, []);
        sides.get(parentIdx).push(idx);
      }
      for (const list of sides.values()) {
        list.sort((a, b) => sideRank(rows[a][1]) - sideRank(rows[b][1]) || a - b);
      }
      const run = (start) => {
        const list = [];
        const seen = new Set();
        for (let idx = start; idx != null && !seen.has(idx); idx = direct.get(idx)) {
          list.push(idx);
          seen.add(idx);
        }
        return list;
      };
      const order = [];
      const kids = new Map();
      const visit = (idx, d, parentOutlineIdx) => {
        depth[idx] = d;
        outlineUp[idx] = parentOutlineIdx;
        order.push(idx);
        const successors = idx === rootIdx || rows[idx][3] === 'root'
          ? run(direct.get(idx))
          : (sides.get(idx) || []).flatMap(run);
        const children = [];
        kids.set(idx, children);
        for (const child of successors) {
          if (depth[child] !== undefined) continue;
          children.push(child);
          visit(child, d + 1, idx);
        }
      };
      visit(rootIdx, 0, -1);
      for (const idx of nodeIndices) {
        if (depth[idx] !== undefined) continue;
        kids.get(rootIdx).push(idx);
        visit(idx, 1, rootIdx);
      }

      let maxDepth = 0;
      for (let i = order.length - 1; i >= 0; i -= 1) {
        const idx = order[i];
        const children = kids.get(idx);
        leaves[idx] = children.length ? children.reduce((sum, child) => sum + leaves[child], 0) : 1;
        maxDepth = Math.max(maxDepth, depth[idx]);
      }
      const ring = Math.max(16, Math.min(46, 7 * Math.sqrt(nodeIndices.length) / Math.max(1, maxDepth) * 1.6));
      const spread = (idx, a0, a1) => {
        const d = depth[idx];
        const angle = (a0 + a1) / 2;
        localX[idx] = Math.cos(angle) * d * ring;
        localY[idx] = Math.sin(angle) * d * ring;
        let start = a0;
        const total = leaves[idx];
        for (const child of kids.get(idx)) {
          const span = (a1 - a0) * leaves[child] / total;
          spread(child, start, start + span);
          start += span;
        }
      };
      spread(rootIdx, -Math.PI / 2, Math.PI * 1.5);
      const edges = [];
      for (const idx of order) {
        if (outlineUp[idx] >= 0) edges.push(outlineUp[idx], idx);
      }
      const r = Math.max(26, maxDepth * ring + 18);
      trees.push({
        id: info.tree, root: rows[rootIdx][1], x: 0, y: 0, r, angle: 0,
        count: info.count ?? nodeIndices.length, workspace: info.workspace, kind: info.kind,
        title: info.title, treeIdx, nodeIndices, edges,
      });
    }

    const x = new Array(n);
    const y = new Array(n);
    const gap = 46;
    const circumference = trees.reduce((sum, t) => sum + t.r * 2 + gap, 0);
    const R = trees.length > 1 ? Math.max(circumference / (2 * Math.PI), trees[0].r + 40) : 0;
    let along = 0;
    for (const t of trees) {
      const angle = -Math.PI / 2 + ((along + t.r + gap / 2) / circumference) * Math.PI * 2;
      along += t.r * 2 + gap;
      t.x = Math.cos(angle) * R;
      t.y = Math.sin(angle) * R;
      t.angle = angle;
      for (const idx of t.nodeIndices) {
        x[idx] = t.x + localX[idx];
        y[idx] = t.y + localY[idx];
      }
    }

    const bundles = new Map();
    const termBundles = new Map();
    const bundle = (into, fromTreeIdx, fromId, targetIndices) => {
      for (const targetIdx of targetIndices) {
        const toTreeIdx = nodeTreeIdx[targetIdx];
        if (toTreeIdx == null || toTreeIdx === fromTreeIdx) continue;
        const toId = treeInfo[toTreeIdx].tree;
        const key = fromId < toId ? fromId + '\u0000' + toId : toId + '\u0000' + fromId;
        into.set(key, (into.get(key) || 0) + 1);
      }
    };
    for (let idx = 0; idx < n; idx += 1) {
      const fromTreeIdx = nodeTreeIdx[idx];
      const fromId = treeInfo[fromTreeIdx].tree;
      bundle(bundles, fromTreeIdx, fromId, rows[idx][6] || []);
      bundle(termBundles, fromTreeIdx, fromId, rows[idx][7] || []);
    }
    const listed = (map) => [...map].map(([key, count]) => {
      const [a, b] = key.split('\u0000');
      return { a, b, count };
    });
    return { packed: true, rows, trees, x, y, depth, nodeTreeIdx, byAddress, R,
      bundles: listed(bundles), termBundles: listed(termBundles) };
  }

  // ------------------------------------------------------------ the Table
  // The Table is a free working surface: a reader lays Cards from anywhere in the slip-box on
  // it, side by side. Positions are the top-left corners of cards of one size; a reader moves
  // cards by hand, and these helpers only suggest places (all at most quadratic in the few
  // dozen cards a Table holds).
  const TABLE = { w: 236, h: 150, gap: 30 };

  /** Folgezettel order: by tree (Topic numbers first, by value), then segment by segment. */
  function addressOrder(a, b) {
    const split = (address) => {
      const at = address.indexOf('/');
      return at < 0 ? [address, []] : [address.slice(0, at), address.slice(at + 1).split('|')];
    };
    const [ta, sa] = split(a);
    const [tb, sb] = split(b);
    if (ta !== tb) {
      const na = /^\d+$/.test(ta); const nb = /^\d+$/.test(tb);
      if (na && nb) return Number(ta) - Number(tb);
      if (na !== nb) return na ? -1 : 1;
      return ta < tb ? -1 : 1;
    }
    for (let i = 0; i < Math.max(sa.length, sb.length); i += 1) {
      if (i >= sa.length) return -1;
      if (i >= sb.length) return 1;
      const x = sa[i]; const y = sb[i];
      if (x === y) continue;
      const nx = /^\d+$/.test(x); const ny = /^\d+$/.test(y);
      if (nx && ny) return Number(x) - Number(y);
      if (nx !== ny) return nx ? -1 : 1;
      return sideRank('|' + x) - sideRank('|' + y);
    }
    return 0;
  }

  const overlaps = (a, b, pad) =>
    a.x < b.x + b.w + pad && b.x < a.x + a.w + pad && a.y < b.y + b.h + pad && b.y < a.y + a.h + pad;

  /**
   * The nearest free place to `want` (a top-left corner) for one more card, searched ring by
   * ring on a half-card grid; `rects` are the cards already lying there. Places on the same
   * row come first, as a hand lays a card beside the last.
   */
  function freeSpot(rects, want, size = TABLE) {
    const sx = (size.w + size.gap) / 2;
    const sy = (size.h + size.gap) / 2;
    const fits = (x, y) => !rects.some((r) => overlaps({ x, y, w: size.w, h: size.h }, r, size.gap * 0.6));
    for (let ring = 0; ring < 40; ring += 1) {
      const spots = [];
      for (let i = -ring; i <= ring; i += 1) {
        for (let j = -ring; j <= ring; j += 1) {
          if (Math.max(Math.abs(i), Math.abs(j)) === ring) spots.push({ x: want.x + i * sx, y: want.y + j * sy });
        }
      }
      // Right and below before left and above, as a hand lays out cards.
      const cost = (p) => Math.hypot(p.x - want.x, (p.y - want.y) * 1.6) * (p.x < want.x ? 1.3 : 1) * (p.y < want.y ? 1.15 : 1);
      spots.sort((p, q) => cost(p) - cost(q));
      for (const p of spots) if (fits(p.x, p.y)) return p;
    }
    return { x: want.x, y: want.y };
  }

  /**
   * An order to read a set of Cards in: each Card that no other Card on the set links starts a
   * chain, and a chain follows Links depth first; Folgezettel order breaks ties.
   */
  function readingOrder(addresses, linksOf) {
    const on = new Set(addresses);
    const sorted = [...on].sort(addressOrder);
    const into = new Map(sorted.map((address) => [address, 0]));
    for (const address of sorted) {
      for (const target of linksOf(address)) if (on.has(target) && target !== address) into.set(target, into.get(target) + 1);
    }
    const order = [];
    const seen = new Set();
    const walk = (address) => {
      if (seen.has(address)) return;
      seen.add(address);
      order.push(address);
      for (const target of linksOf(address)) if (on.has(target)) walk(target);
    };
    for (const address of sorted) if (!into.get(address)) walk(address);
    for (const address of sorted) walk(address);
    return order;
  }

  /** Cards in rows, left to right, in the order given: an argument laid out to write from. */
  function lineUp(order, size = TABLE) {
    const perRow = Math.max(3, Math.min(6, Math.ceil(Math.sqrt(order.length * 1.5))));
    return new Map(order.map((address, i) => [address, {
      x: (i % perRow) * (size.w + size.gap),
      y: Math.floor(i / perRow) * (size.h + size.gap),
    }]));
  }

  /**
   * The card held in the middle and the others in the cells of a grid around it, nearest cells
   * first: the cards it relates to take the cells beside it, the rest lie further out. Beside
   * comes before above and below, and the cells go round clockwise from the right, so a set
   * stays compact enough to read at full size.
   */
  function gather(addresses, focus, isNear, size = TABLE) {
    const pos = new Map();
    const cw = size.w + size.gap;
    const ch = size.h + size.gap;
    const held = addresses.includes(focus);
    const others = addresses.filter((address) => address !== focus);
    const ordered = [...others.filter((address) => isNear(address)), ...others.filter((address) => !isNear(address))];
    if (held) pos.set(focus, { x: -size.w / 2, y: -size.h / 2 });
    const reach = Math.ceil(Math.sqrt(ordered.length + 1)) + 1;
    const cells = [];
    for (let i = -reach; i <= reach; i += 1) {
      for (let j = -reach; j <= reach; j += 1) {
        if (held && i === 0 && j === 0) continue;
        const turn = (Math.atan2(j, i) + Math.PI * 2) % (Math.PI * 2);
        cells.push({ i, j, d: Math.round(Math.hypot(i * cw, j * ch * 1.6)), turn });
      }
    }
    cells.sort((a, b) => a.d - b.d || a.turn - b.turn);
    ordered.forEach((address, k) => {
      const cell = cells[k];
      pos.set(address, { x: cell.i * cw - size.w / 2, y: cell.j * ch - size.h / 2 });
    });
    return pos;
  }

  /**
   * Cards by tree, one column per tree, each column shingled in Folgezettel order the way
   * cards stand in a drawer: each card covers the one before it below its title.
   */
  function byTree(addresses, size = TABLE) {
    const trees = new Map();
    for (const address of [...addresses].sort(addressOrder)) {
      const tree = address.includes('/') ? address.slice(0, address.indexOf('/')) : address;
      if (!trees.has(tree)) trees.set(tree, []);
      trees.get(tree).push(address);
    }
    const pos = new Map();
    let column = 0;
    for (const list of trees.values()) {
      list.forEach((address, i) => pos.set(address, { x: column * (size.w + size.gap * 1.4), y: i * 78 }));
      column += 1;
    }
    return pos;
  }

  /** Where the line from the centre of `r` toward `p` leaves `r`. */
  function edgePoint(r, p) {
    const cx = r.x + r.w / 2; const cy = r.y + r.h / 2;
    const dx = p.x - cx; const dy = p.y - cy;
    const s = Math.min(dx ? (r.w / 2) / Math.abs(dx) : Infinity, dy ? (r.h / 2) / Math.abs(dy) : Infinity, 1);
    return { x: cx + dx * s, y: cy + dy * s };
  }

  /**
   * A thread from card `a` to card `b`: from edge to edge, sagging a little as a string does
   * under its own weight; a thread back from `b` to `a` sags the other way. Returns its path,
   * its middle (for a label), and its end and direction (for a tip).
   */
  function thread(a, b, back = false) {
    const ca = { x: a.x + a.w / 2, y: a.y + a.h / 2 };
    const cb = { x: b.x + b.w / 2, y: b.y + b.h / 2 };
    const pa = edgePoint(a, cb);
    const pb = edgePoint(b, ca);
    const dx = pb.x - pa.x; const dy = pb.y - pa.y;
    const len = Math.hypot(dx, dy) || 1;
    const sag = Math.min(46, 10 + len * 0.1) * (back ? -1 : 1);
    // Gravity pulls down; a nearly vertical thread bows sideways instead.
    const nx = Math.abs(dx) / len; const ny = 1 - nx;
    const cx = (pa.x + pb.x) / 2 + sag * ny * 0.6;
    const cy = (pa.y + pb.y) / 2 + sag * nx;
    return {
      d: `M ${pa.x} ${pa.y} Q ${cx} ${cy} ${pb.x} ${pb.y}`,
      mid: { x: (pa.x + 2 * cx + pb.x) / 4, y: (pa.y + 2 * cy + pb.y) / 4 },
      end: pb,
      angle: Math.atan2(pb.y - cy, pb.x - cx),
    };
  }

  /**
   * The theory board: a Theory Card's units laid out by dependency. `units` come in
   * dependency order (`math.order`), each with its `form` and the units of the theory it
   * `cites`. A unit lies one row below the deepest unit it cites, under the mean slot of
   * those units (ties keep the dependency order). An axiom lies on the bottom row: it holds
   * the theory up. A corollary that follows from one result alone, and that no unit cites,
   * hangs under that result instead of taking a slot. Linear in units and citations.
   * Returns { rows: [[address]], base: [address], hung: Map(address -> [address]) }.
   */
  function theoryRows(units) {
    const index = new Map(units.map((unit, at) => [unit.address, at]));
    const cited = new Set();
    for (const unit of units) for (const premise of unit.cites || []) cited.add(premise);
    const formOf = new Map(units.map((unit) => [unit.address, unit.form]));
    const base = units.filter((unit) => unit.form === 'axiom').map((unit) => unit.address);
    const hung = new Map();
    const hanging = new Set();
    for (const unit of units) {
      const premises = (unit.cites || []).filter((premise) => index.has(premise));
      const host = premises[0];
      if (unit.form !== 'corollary' || premises.length !== 1 || cited.has(unit.address)) continue;
      if (formOf.get(host) === 'axiom' || hanging.has(host)) continue;
      if (!hung.has(host)) hung.set(host, []);
      hung.get(host).push(unit.address);
      hanging.add(unit.address);
    }
    const depth = new Map();
    const rows = [];
    for (const unit of units) {
      if (hanging.has(unit.address) || formOf.get(unit.address) === 'axiom') continue;
      let d = 0;
      for (const premise of unit.cites || []) if (depth.has(premise)) d = Math.max(d, depth.get(premise) + 1);
      depth.set(unit.address, d);
      (rows[d] ||= []).push(unit);
    }
    const slot = new Map();
    const placed = rows.filter(Boolean).map((row) => {
      const key = new Map(row.map((unit) => {
        const xs = (unit.cites || []).map((premise) => slot.get(premise)).filter((x) => x !== undefined);
        return [unit.address, xs.length ? xs.reduce((a, b) => a + b, 0) / xs.length : (index.get(unit.address) + 0.5) / units.length];
      }));
      row.sort((a, b) => key.get(a.address) - key.get(b.address) || index.get(a.address) - index.get(b.address));
      row.forEach((unit, at) => slot.set(unit.address, (at + 0.5) / row.length));
      return row.map((unit) => unit.address);
    });
    return { rows: placed, base, hung };
  }

  /**
   * The labels a text names: hypotheses `H1`, `H2`, ... and clauses `C1`, `C2`, ..., as
   * `(H1)`, `（H1）`, or a bare `H1` that no letter or digit touches.
   */
  function labelsIn(text) {
    const found = new Set();
    for (const match of String(text || '').matchAll(/(?<![A-Za-z0-9])([HC][0-9]+)(?![0-9])/g)) found.add(match[1]);
    return found;
  }

  /**
   * The stations of a unit in one reading mode, from its study order (`math.study`: the
   * Learn passes, then the recall pass). Learn takes every station but the recall pass, and
   * the proof plan's station (`isPlan`) shows the tools of every step it plans. Review recalls
   * the statement, then each Why and Boundary station face down, then the exercises. Look
   * up is one station: the statement alone, with every tool its proof cites.
   */
  function studyStations(study, mode, head, isPlan = () => false) {
    const learn = (study || []).filter((station) => station.pass !== 'recall');
    const tools = [];
    const seen = new Set();
    for (const station of learn) {
      for (const tool of station.tools || []) {
        if (!seen.has(tool.address)) { seen.add(tool.address); tools.push(tool); }
      }
    }
    const blank = { companions: [], details: [], tools: [] };
    if (mode === 'lookup') return [{ ...blank, pass: 'look up', focus: [head], tools, lookup: true }];
    if (mode === 'review') {
      const recall = (study || []).filter((station) => station.pass === 'recall');
      const statement = recall.find((station) => station.focus.includes(head)) || { ...blank, pass: 'recall', focus: [head] };
      const middle = learn.filter((station) => station.pass === 'why' || station.pass === 'boundary');
      const exercises = recall.filter((station) => station !== statement);
      return [statement, ...middle, ...exercises].map((station) => ({ ...blank, ...station, face_down: true }));
    }
    return learn.map((station) => (station.focus.some(isPlan) && station.pass === 'why'
      ? { ...blank, ...station, tools: tools.length ? tools : station.tools || [] }
      : { ...blank, ...station }));
  }

  /**
   * The stations of a whole theory in one run, from its theory report (`math.study`,
   * `math.tools`). Learn: Orient (the Theory Card, its first main results beside it), then for
   * each main result its prerequisite path and the result itself, each unit by its own Meet,
   * Why, and Boundary stations, then Connect (the Theory Card, the theories that use it, its
   * tools as tabs) and Recall (each main result face down). Review: each main result's own
   * Review stations. Look up: the Theory Card with its first main results. `unitStations(unit)`
   * gives a unit's stations in the same mode. Each station names its `unit` (the theory's own
   * stations name the Theory Card).
   */
  function theoryRun(math, head, mode, unitStations) {
    const study = (math && math.study) || [];
    const pass = (name) => study.find((station) => station.pass === name);
    const blank = { companions: [], details: [], tools: [] };
    const own = (station) => ({ ...blank, ...station, unit: head });
    const mains = (pass('recall') || {}).focus || [];
    const units = (list, keep) => list.flatMap((unit) => unitStations(unit)
      .filter((station) => !keep || keep.includes(station.pass))
      .map((station) => ({ ...blank, ...station, unit })));
    if (mode === 'lookup') return [own({ pass: 'look up', focus: [head], companions: mains.slice(0, 3), lookup: true })];
    if (mode === 'review') return units(mains);
    const run = [];
    const orient = pass('orient');
    if (orient) run.push(own({ pass: 'orient', focus: orient.focus, companions: orient.companions || [] }));
    for (const result of (pass('path') || {}).results || []) {
      run.push(...units([...result.path, result.result], ['meet', 'why', 'boundary']));
    }
    const connect = pass('connect');
    if (connect) {
      const tools = (math.tools || []).filter((tool) => (connect.tools || []).includes(tool.address));
      run.push(own({ pass: 'connect', focus: connect.focus, companions: (connect.users || []).filter(Boolean).slice(0, 3), tools }));
    }
    run.push(...mains.map((at) => own({ pass: 'recall', focus: [at], face_down: true })));
    return run;
  }
  /**
   * The model board in blocks (#200, #201; docs/model-board-blocks-proposal.md §3a). `blocks` are
   * the model's blocks in reading order (`id` at least), `edges` its `block_edges`, `focus` the open
   * block's id or null (the Model Card itself is open).
   *
   * Attention: the focus block; its previous and next block and the two blocks it shares the most
   * Links with are `support`; every other block is `far`. With no focus every block is `near`.
   * Ribbons: one per block pair and kind (`refers` only with `options.refers`), each in a lane of the
   * right gutter; a ribbon never shares a lane with one whose span overlaps it, shorter spans
   * inside. `up` marks a rests-on ribbon from a block to a later one (the forward fault); `hot` one
   * that touches the focus. Ports: per Card, the blocks its Links leave to (`out`) or come from (`in`).
   *
   * With `options.backbone` and no focus (the Model Card is open), the overview draws only each
   * block's heaviest rests-on ribbon to an earlier block and every `up` ribbon; `folded` counts
   * the rest. `options.hover` (a block id) draws that block's ribbons instead and moves no tray.
   * `unanchored`: the chapter blocks after the first with no rests-on edge to an earlier block.
   * Each ribbon has a `fromSlot` and a `toSlot`: its rank among the ribbons that meet that tray,
   * so two ribbons never leave or reach a tray at one point.
   * Linear in blocks plus edges, apart from the lane search over the lanes in use.
   */
  function blockLayout(blocks, edges, focus, options = {}) {
    const at = new Map(blocks.map((b, i) => [b.id, i]));
    const shown = edges.filter((e) => at.has(e.from_block) && at.has(e.to_block) && (options.refers || e.kind !== 'refers'));
    const f = focus != null && at.has(focus) ? at.get(focus) : null;
    // With `focusOnly`, an open block (or the block pointed at) draws only its own ribbons: the
    // others would compete with it. With no focus, the backbone stands for the whole model.
    const lens = f != null ? f : options.hover != null && at.has(options.hover) ? at.get(options.hover) : null;
    const isUp = (e) => e.kind === 'rests-on' && at.get(e.from_block) < at.get(e.to_block);
    let drawn = shown;
    if (options.focusOnly && lens != null) drawn = shown.filter((e) => at.get(e.from_block) === lens || at.get(e.to_block) === lens);
    else if (options.backbone && f == null) {
      const best = new Map();
      for (const e of shown) {
        if (e.kind !== 'rests-on' || isUp(e)) continue;
        const was = best.get(e.from_block);
        if (!was || e.count > was.count || (e.count === was.count && at.get(e.to_block) > at.get(was.to_block))) best.set(e.from_block, e);
      }
      const keep = new Set(best.values());
      drawn = shown.filter((e) => keep.has(e) || isUp(e));
    }
    const anchored = new Set(edges.filter((e) => e.kind === 'rests-on' && at.has(e.from_block) && at.has(e.to_block) && !isUp(e) && e.from_block !== e.to_block).map((e) => e.from_block));
    const unanchored = blocks.filter((b, i) => i > 0 && b.kind === 'chapter' && !anchored.has(b.id)).map((b) => b.id);
    const support = new Set();
    if (f != null) {
      if (f > 0) support.add(f - 1);
      if (f < blocks.length - 1) support.add(f + 1);
      const weight = new Map();
      for (const e of shown) {
        const a = at.get(e.from_block);
        const b = at.get(e.to_block);
        const other = a === f ? b : b === f ? a : null;
        if (other != null && other !== f) weight.set(other, (weight.get(other) || 0) + e.count);
      }
      [...weight.entries()].filter(([i]) => !support.has(i)).sort((x, y) => y[1] - x[1] || x[0] - y[0]).slice(0, 2).forEach(([i]) => support.add(i));
    }
    const trays = blocks.map((b, i) => ({ id: b.id, level: f == null ? 'near' : i === f ? 'focus' : support.has(i) ? 'support' : 'far' }));
    const lanes = [];
    const ribbons = drawn
      .map((e) => {
        const a = at.get(e.from_block);
        const b = at.get(e.to_block);
        return { ...e, lo: Math.min(a, b), hi: Math.max(a, b), up: isUp(e), hot: lens != null && (a === lens || b === lens) };
      })
      .sort((x, y) => (x.hi - x.lo) - (y.hi - y.lo) || x.lo - y.lo)
      .map((r) => {
        let lane = 0;
        while ((lanes[lane] || []).some(([lo, hi]) => r.lo < hi && lo < r.hi)) lane += 1;
        (lanes[lane] ||= []).push([r.lo, r.hi]);
        return { ...r, lane };
      });
    const ports = {};
    const add = (card, dir, block) => {
      const list = (ports[card] ||= []);
      const found = list.find((p) => p.dir === dir && p.block === block);
      if (found) found.count += 1;
      else list.push({ dir, block, count: 1 });
    };
    for (const e of shown) for (const p of e.pairs || []) { add(p.from, 'out', e.to_block); add(p.to, 'in', e.from_block); }
    // Slots: where several ribbons meet one tray, the outer lane meets it lowest.
    const meet = new Map();
    for (const r of ribbons) for (const end of [r.from_block, r.to_block]) (meet.get(end) || meet.set(end, []).get(end)).push(r);
    for (const list of meet.values()) list.sort((x, y) => x.lane - y.lane);
    for (const r of ribbons) {
      r.fromSlot = meet.get(r.from_block).indexOf(r);
      r.toSlot = meet.get(r.to_block).indexOf(r);
    }
    return { trays, ribbons, ports, lanes: lanes.length, folded: shown.length - drawn.length, unanchored };
  }

  /**
   * The two-block view of one ribbon (#201): the Cards of the block rested on (`to`) on the left,
   * the Cards that rest on them on the right, each once in Folgezettel order, and per Card pair one
   * thread `[left index, right index]`.
   */
  /**
   * The model network's tree (#200, #201): each block's parent is the earlier block it rests on
   * most (ties to the later block); a block with none is a root. `children` lists each parent's
   * blocks in reading order. Plain references and rests-on Links to later blocks never make a parent.
   */
  function blockTree(blocks, edges) {
    const at = new Map(blocks.map((b, i) => [b.id, i]));
    const best = new Map();
    for (const e of edges) {
      if (e.kind !== 'rests-on' || !at.has(e.from_block) || !at.has(e.to_block) || at.get(e.to_block) >= at.get(e.from_block)) continue;
      const was = best.get(e.from_block);
      if (!was || e.count > was.count || (e.count === was.count && at.get(e.to_block) > at.get(was.to_block))) best.set(e.from_block, e);
    }
    const parent = {};
    const children = {};
    const roots = [];
    for (const b of blocks) {
      const p = best.get(b.id);
      parent[b.id] = p ? p.to_block : null;
      if (p) (children[p.to_block] ||= []).push(b.id);
      else roots.push(b.id);
    }
    return { parent, children, roots };
  }

  /**
   * A tidy tree laid out top to bottom (#200, #201): one layer per depth, as tall as its tallest
   * card; siblings left to right in the given order, each subtree packed against the one before it
   * by their contours (layer by layer, so a small subtree tucks in beside a wide one); a parent
   * centred over its first and last child; roots side by side. `size(id)` gives `{w, h}`. Returns
   * each card's box `{x, y, w, h, cx, depth}` and the whole width and height. Cards times layers.
   */
  function treeLayout(roots, children, size, options = {}) {
    const gapX = options.gapX ?? 14;
    const gapY = options.gapY ?? 34;
    const kids = (id) => children[id] || [];
    const depth = {};
    const layerH = [];
    // Each subtree is laid out on its own, x relative to its left edge, with its contour: the
    // leftmost and rightmost x it holds on each layer below its root.
    const sub = (id, d) => {
      depth[id] = d;
      const s = size(id);
      layerH[d] = Math.max(layerH[d] || 0, s.h);
      const list = kids(id).map((c) => sub(c, d + 1));
      const xs = { [id]: 0 };
      let left = [];
      let right = [];
      let cx;
      if (!list.length) {
        cx = s.w / 2;
      } else {
        const offsets = [];
        list.forEach((t, i) => {
          let off = 0;
          if (i) for (let k = 0; k < Math.min(right.length, t.left.length); k += 1) off = Math.max(off, right[k] + gapX - t.left[k]);
          offsets.push(off);
          for (let k = 0; k < t.left.length; k += 1) {
            left[k] = left[k] === undefined ? t.left[k] + off : Math.min(left[k], t.left[k] + off);
            right[k] = right[k] === undefined ? t.right[k] + off : Math.max(right[k], t.right[k] + off);
          }
          for (const [n, x] of Object.entries(t.xs)) xs[n] = x + off;
        });
        cx = (list[0].cx + offsets[0] + list[list.length - 1].cx + offsets[list.length - 1]) / 2;
      }
      xs[id] = cx - s.w / 2;
      left = [xs[id], ...left];
      right = [xs[id] + s.w, ...right];
      // Normalise: the subtree's leftmost point is 0.
      const min = Math.min(...left);
      if (min) {
        for (const n of Object.keys(xs)) xs[n] -= min;
        left = left.map((x) => x - min);
        right = right.map((x) => x - min);
        cx -= min;
      }
      return { xs, left, right, cx };
    };
    const forest = { xs: {}, left: [], right: [] };
    roots.forEach((r, i) => {
      const t = sub(r, 0);
      let off = 0;
      if (i) for (let k = 0; k < Math.min(forest.right.length, t.left.length); k += 1) off = Math.max(off, forest.right[k] + gapX * 2 - t.left[k]);
      for (let k = 0; k < t.left.length; k += 1) {
        forest.left[k] = forest.left[k] === undefined ? t.left[k] + off : Math.min(forest.left[k], t.left[k] + off);
        forest.right[k] = forest.right[k] === undefined ? t.right[k] + off : Math.max(forest.right[k], t.right[k] + off);
      }
      for (const [n, x] of Object.entries(t.xs)) forest.xs[n] = x + off;
    });
    const top = [];
    layerH.reduce((y, h, d) => { top[d] = y; return y + h + gapY; }, 0);
    const pos = {};
    for (const [id, x] of Object.entries(forest.xs)) {
      const s = size(id);
      const d = depth[id];
      pos[id] = { x, y: top[d] + (layerH[d] - s.h) / 2, w: s.w, h: s.h, cx: x + s.w / 2, depth: d };
    }
    const width = forest.right.length ? Math.max(...forest.right) - Math.min(0, ...forest.left) : 0;
    const height = layerH.length ? top[layerH.length - 1] + layerH[layerH.length - 1] : 0;
    return { pos, width, height };
  }

  /**
   * A thread of the model network from `p1` (on its premise's edge) to `p2` (on its dependent's
   * edge). With no card in the layers between them it is one curve. Otherwise it leaves into the
   * gap beside its premise (`half` the layer gap away), runs along the free corridor between the
   * cards `between` (the one nearest its own line, `shift` apart from its neighbours), and enters
   * its dependent from the gap beside it, corners rounded. `options.lane` forces the corridor: the
   * lines of one bundle share it as a trunk (`trunks`). Returns `{ d, mid, lane }`.
   */
  function threadPath(p1, p2, between, options = {}) {
    const half = options.half ?? 17;
    const down = p1.y < p2.y;
    if (!between.length) {
      const k = Math.max(18, Math.abs(p2.y - p1.y) * 0.45) * (down ? 1 : -1);
      return { d: `M ${p1.x} ${p1.y} C ${p1.x} ${p1.y + k} ${p2.x} ${p2.y - k} ${p2.x} ${p2.y}`, mid: { x: (p1.x + p2.x) / 2, y: (p1.y + p2.y) / 2 }, lane: null, points: [[p1.x, p1.y], [p2.x, p2.y]] };
    }
    const spans = between.map((b) => [b.x - 6, b.x + b.w + 6]).sort((a, b) => a[0] - b[0]);
    const merged = [];
    for (const s of spans) {
      const last = merged[merged.length - 1];
      if (last && s[0] <= last[1]) last[1] = Math.max(last[1], s[1]);
      else merged.push([...s]);
    }
    const free = [merged[0][0] - 8, merged[merged.length - 1][1] + 8];
    for (let i = 1; i < merged.length; i += 1) if (merged[i][0] - merged[i - 1][1] >= 8) free.push((merged[i][0] + merged[i - 1][1]) / 2);
    const line = (p1.x + p2.x) / 2;
    const lane = (options.lane ?? free.sort((a, b) => Math.abs(a - line) - Math.abs(b - line) || b - a)[0]) + (options.shift || 0);
    const g1 = p1.y + (down ? half : -half);
    const g2 = p2.y + (down ? -half : half);
    const pts = [[p1.x, p1.y], [p1.x, g1], [lane, g1], [lane, g2], [p2.x, g2], [p2.x, p2.y]]
      .filter((p, i, all) => i === 0 || p[0] !== all[i - 1][0] || p[1] !== all[i - 1][1]);
    const points = pts.map((p) => [...p]);
    let d = `M ${pts[0][0]} ${pts[0][1]}`;
    const seg = (a, b) => (a[0] === b[0] ? `V ${b[1]}` : `H ${b[0]}`);
    for (let i = 1; i < pts.length - 1; i += 1) {
      const [a, c, b] = [pts[i - 1], pts[i], pts[i + 1]];
      const r = Math.min(10, Math.hypot(c[0] - a[0], c[1] - a[1]) / 2, Math.hypot(b[0] - c[0], b[1] - c[1]) / 2);
      const before = [c[0] - Math.sign(c[0] - a[0]) * r, c[1] - Math.sign(c[1] - a[1]) * r];
      const after = [c[0] + Math.sign(b[0] - c[0]) * r, c[1] + Math.sign(b[1] - c[1]) * r];
      d += ` ${seg(a, before)} Q ${c[0]} ${c[1]} ${after[0]} ${after[1]}`;
      pts[i] = after;
    }
    d += ` ${seg(pts[pts.length - 2], pts[pts.length - 1])}`;
    return { d, mid: { x: lane, y: (g1 + g2) / 2 }, lane, points };
  }

  /**
   * The trunks of the transit map: the lines that leave one premise downward past other cards run
   * along one corridor and branch off at each dependent's layer, as a metro line with branches,
   * instead of one corridor per line side by side. `lines` are `{ key, premise, dependent }` with
   * the two cards' boxes `{ x, y, w, h, cx, depth }`; `boxes` are every card on the board. A
   * premise with two or more such lines gets one trunk: the free corridor (as `threadPath` finds
   * it) across every layer between the premise and its deepest dependent. Returns a Map from each
   * bundled line's key to its corridor x.
   */
  function trunks(lines, boxes) {
    const byPremise = new Map();
    for (const l of lines) {
      if (l.dependent.depth - l.premise.depth < 2) continue;
      (byPremise.get(l.premise) || byPremise.set(l.premise, []).get(l.premise)).push(l);
    }
    const lane = new Map();
    for (const [premise, group] of byPremise) {
      if (group.length < 2) continue;
      const deepest = group.reduce((a, b) => (b.dependent.depth > a.dependent.depth ? b : a));
      const between = boxes.filter((q) => q.depth > premise.depth && q.depth < deepest.dependent.depth);
      const route = threadPath({ x: premise.cx, y: premise.y + premise.h }, { x: deepest.dependent.cx, y: deepest.dependent.y }, between);
      if (route.lane == null) continue;
      for (const l of group) lane.set(l.key, route.lane);
    }
    return lane;
  }

  /**
   * Which blocks may shrink to a tab when the board is too tall for the reader (a level of detail,
   * as a metro map draws plain stations as ticks and interchanges and termini in full). `keep` are
   * never shrunk (the open block and its supporting cards, the setting). Roots stay. The others in
   * order: plain stations first (one tree child: a stop along a line), the middle of the longest line
   * first, then termini (no child), then interchanges (several children); inside a class, the block
   * with fewer Links first, then the later block. Linear in blocks plus edges, plus a sort.
   */
  function demotionOrder(blocks, tree, edges, keep = new Set()) {
    const at = new Map(blocks.map((b, i) => [b.id, i]));
    const weight = new Map();
    for (const e of edges) for (const id of [e.from_block, e.to_block]) weight.set(id, (weight.get(id) || 0) + (e.count || 1));
    const kids = (id) => tree.children[id] || [];
    const plain = (id) => tree.parent[id] != null && kids(id).length === 1;
    // Each plain station's line: the run of plain stations it lies on, and how far it is from the ends.
    const line = new Map();
    for (const b of blocks) {
      if (!plain(b.id) || (tree.parent[b.id] != null && plain(tree.parent[b.id]) && kids(tree.parent[b.id])[0] === b.id)) continue;
      const run = [b.id];
      while (plain(kids(run[run.length - 1])[0])) run.push(kids(run[run.length - 1])[0]);
      run.forEach((id, i) => line.set(id, { length: run.length, middle: Math.min(i, run.length - 1 - i) }));
    }
    const cls = (id) => (plain(id) ? 0 : kids(id).length === 0 ? 1 : 2);
    return blocks
      .map((b) => b.id)
      .filter((id) => !keep.has(id) && tree.parent[id] != null)
      .sort((x, y) => cls(x) - cls(y)
        || ((line.get(y) || {}).length || 0) - ((line.get(x) || {}).length || 0)
        || ((line.get(y) || {}).middle || 0) - ((line.get(x) || {}).middle || 0)
        || (weight.get(x) || 0) - (weight.get(y) || 0)
        || at.get(y) - at.get(x));
  }

  /**
   * A tidy tree whose long lines of small cards fold into rows (a metro line drawn along the page,
   * not down it): a run of two or more `small` blocks, each the only tree child of the one before,
   * lies left to right in one layer, `gap` apart, at most `maxRun` to a row (a longer run makes
   * several rows, one under the other). Otherwise as `treeLayout`. Each folded card's box carries
   * `run` (its run's id) and `ri` (its place in the run). Returns `{ pos, width, height, runs }`.
   */
  function foldedTreeLayout(roots, children, size, options = {}) {
    const small = options.small || (() => false);
    const maxRun = Math.max(2, options.maxRun ?? 8);
    const gap = options.runGap ?? 10;
    const kids = (id) => children[id] || [];
    const runs = {};
    const head = {};
    const walk = (id) => {
      let run = [id];
      if (small(id)) {
        while (run.length < maxRun && kids(run[run.length - 1]).length === 1 && small(kids(run[run.length - 1])[0])) run.push(kids(run[run.length - 1])[0]);
      }
      if (run.length < 2) run = [id];
      const key = run.length > 1 ? `run:${run[0]}` : id;
      if (run.length > 1) { runs[key] = run; head[run[0]] = key; }
      for (const k of kids(run[run.length - 1])) walk(k);
    };
    roots.forEach(walk);
    const folded = {};
    const name = (id) => head[id] || id;
    for (const [key, run] of Object.entries(runs)) folded[key] = kids(run[run.length - 1]).map(name);
    const inRun = new Set(Object.values(runs).flat());
    for (const id of Object.keys(children)) if (!inRun.has(id)) folded[id] = kids(id).map(name);
    const sizeOf = (id) => {
      const run = runs[id];
      if (!run) return size(id);
      const boxes = run.map(size);
      return { w: boxes.reduce((n, b) => n + b.w, 0) + gap * (run.length - 1), h: Math.max(...boxes.map((b) => b.h)) };
    };
    const lay = treeLayout(roots.map(name), folded, sizeOf, options);
    const pos = {};
    for (const [id, box] of Object.entries(lay.pos)) {
      const run = runs[id];
      if (!run) { pos[id] = box; continue; }
      let x = box.x;
      run.forEach((m, ri) => {
        const s = size(m);
        pos[m] = { x, y: box.y + (box.h - s.h) / 2, w: s.w, h: s.h, cx: x + s.w / 2, depth: box.depth, run: id, ri };
        x += s.w + gap;
      });
    }
    return { pos, width: lay.width, height: lay.height, runs };
  }

  /**
   * How far a pinned card leans about its pin (#201): a small angle from its address, -1.2° to
   * 1.2°, so the board looks pinned by hand and the same card always hangs the same way.
   */
  function tilt(address) {
    let hash = 2166136261;
    for (const ch of String(address)) {
      hash ^= ch.codePointAt(0);
      hash = Math.imul(hash, 16777619) >>> 0;
    }
    return Math.round(((hash % 2401) / 1000 - 1.2) * 100) / 100;
  }

  /**
   * A transit line along an orthogonal route (#201): straight legs, and each corner rounded by
   * `radius`, or by half the shorter leg beside it when that is less, as on a metro map.
   */
  function roundedPath(points, radius) {
    const pts = points.map((p) => [...p]);
    const seg = (a, b) => (a[0] === b[0] ? `V ${b[1]}` : `H ${b[0]}`);
    let d = `M ${pts[0][0]} ${pts[0][1]}`;
    for (let i = 1; i < pts.length - 1; i += 1) {
      const [a, c, b] = [pts[i - 1], pts[i], pts[i + 1]];
      const r = Math.min(radius, Math.hypot(c[0] - a[0], c[1] - a[1]) / 2, Math.hypot(b[0] - c[0], b[1] - c[1]) / 2);
      const before = [c[0] - Math.sign(c[0] - a[0]) * r, c[1] - Math.sign(c[1] - a[1]) * r];
      const after = [c[0] + Math.sign(b[0] - c[0]) * r, c[1] + Math.sign(b[1] - c[1]) * r];
      d += ` ${seg(a, before)} Q ${c[0]} ${c[1]} ${after[0]} ${after[1]}`;
      pts[i] = after;
    }
    return `${d} ${seg(pts[pts.length - 2], pts[pts.length - 1])}`;
  }

  function bridgeLayout(edge) {
    const pairs = edge.pairs || [];
    const left = [...new Set(pairs.map((p) => p.to))].sort(addressOrder);
    const right = [...new Set(pairs.map((p) => p.from))].sort(addressOrder);
    const li = new Map(left.map((a, i) => [a, i]));
    const ri = new Map(right.map((a, i) => [a, i]));
    return { left, right, threads: pairs.map((p) => [li.get(p.to), ri.get(p.from)]) };
  }

  /** The world rectangle a camera `{x, y, k}` sees on a `vw` x `vh` viewport (the plane scales
   *  from its top-left corner: screen = cam + world * k). */
  function worldRect(cam, vw, vh) {
    return { x: -cam.x / cam.k, y: -cam.y / cam.k, w: vw / cam.k, h: vh / cam.k };
  }

  const meets = (g, r, m) => g.x + g.w >= r.x - m && g.x <= r.x + r.w + m && g.y + g.h >= r.y - m && g.y <= r.y + r.h + m;

  /** The addresses of the placed nodes that meet `rect` grown by `margin` on every side (#241):
   *  the Map draws only these. An empty rectangle meets nothing. */
  function visible(nodes, rect, margin = 0) {
    const out = new Set();
    if (!(rect.w > 0 && rect.h > 0)) return out;
    for (const n of nodes) if (meets(n, rect, margin)) out.add(n.address);
    return out;
  }

  /** Which Cards a move glides (#240): those whose place changes and that meet `rect` at the start
   *  or the end, so the eye can follow them. A Card with no start does not glide. More than
   *  `limit` moving Cards snap the move, as reduced motion does. */
  function glidePlan(from, to, rect, limit = 150) {
    const moving = new Set();
    for (const [address, b] of to) {
      const a = from.get(address);
      if (!a || (a.x === b.x && a.y === b.y && a.w === b.w && a.h === b.h)) continue;
      if (meets(a, rect, 0) || meets(b, rect, 0)) moving.add(address);
    }
    return { moving, snap: moving.size > limit };
  }

  /** How a reader list of `count` rows or chips folds (#242): more than sixty show fifty, and a
   *  control offers the rest; sixty or fewer show whole. */
  function foldRows(count) {
    return count > 60 ? { shown: 50, hidden: count - 50 } : { shown: count, hidden: 0 };
  }

  /** What a refresh must read (#243), from the old and the new tree fingerprints (tree -> print):
   *  the trees whose print moved or that are new, and the trees that are gone. No old prints, or a
   *  new tree without a print (an older service), ask for the whole graph instead. */
  function changedTrees(old, next) {
    const prints = Object.entries(next || {});
    if (!old || prints.some(([, print]) => !print)) return { graph: true, fetch: [], drop: [] };
    return {
      graph: false,
      fetch: prints.filter(([tree, print]) => old[tree] !== print).map(([tree]) => tree),
      drop: Object.keys(old).filter((tree) => !(tree in next)),
    };
  }

  /** The Literature zone's shelves, in the order the cabinet keeps them. */
  const SHELVES = [
    { id: 'history', label: 'History' },
    { id: 'economics', label: 'Economics' },
    { id: 'mathematics', label: 'Mathematics' },
    { id: 'others', label: 'Others' },
  ];

  /** Literature trees by Literature type, in shelf order. A shelf with nothing on it is left out,
   *  except `keep`, the shelf a caller always draws; a tree with no type stands in Others. */
  function shelves(trees, keep) {
    return SHELVES
      .map((shelf) => ({
        ...shelf,
        trees: trees.filter((tree) => (SHELVES.some((s) => s.id === tree.literature_type) ? tree.literature_type : 'others') === shelf.id),
      }))
      .filter((shelf) => shelf.trees.length || shelf.id === keep);
  }

  /** Which request is the latest (#254): `begin()` numbers a new one, and `isLatest(n)` says
   *  whether request `n` still is, so an answer that arrives after a later move is dropped. */
  function latestOnly() {
    let last = 0;
    return { begin: () => ++last, isLatest: (n) => n === last };
  }

  /** How a Card that has been on its way for `ms` milliseconds shows (#254): nothing for a quick
   *  answer, then a pending reader after 300 ms, and from 5 s a quiet line naming what it waits for. */
  function pendingStage(ms) {
    return ms < 300 ? 'none' : ms < 5000 ? 'pending' : 'slow';
  }

  return {
    worldRect, visible, glidePlan, foldRows, changedTrees, latestOnly, pendingStage, SHELVES, shelves,
    blockLayout, bridgeLayout, blockTree, treeLayout, foldedTreeLayout, demotionOrder, trunks, threadPath, roundedPath, tilt,
    sideRank, outline, coordinateOutline, pathTo, focusLens, edgePath, elbow, edgeSplit, isTermEdge,
    focusEdges, linkArc, constellation, constellationPacked, LOD, GUTTER,
    TABLE, addressOrder, freeSpot, readingOrder, lineUp, gather, byTree, thread,
    theoryRows, labelsIn, studyStations, theoryRun,
  };
});
