/* zt gui connections — pure, DOM-free rules for Connection trees (关联树), Topic-side mounts and the
 * Dependency Lens in the page (docs/multi-tree-coordinates-proposal.md §9.1).
 *
 * The page reads and writes through `POST /api/connection` ({tool, args}: the MCP tool names) as
 * the owner. These rules decide how the answers read: the outline of a tree's stations (the Direct
 * chain of the root as top-level peers, Side branches indented), which tree connections the Map
 * shows for the focused station (anti-hairball default; the full overlay is opt-in), the plain
 * provenance label of every edge ("In this tree · ~7" vs "In the Card · BookB/5|a|2"), directed
 * assertions as sentences, the citation and bookmark a copy action writes, and the station route.
 * The server recomputes every fact; nothing here is authoritative. Like lock.js this module runs
 * in the page and under Node.
 */
(function (root, factory) {
  const api = factory();
  if (typeof module === 'object' && module.exports) module.exports = api;
  else root.ZtConnections = api;
})(typeof self !== 'undefined' ? self : this, () => {
  'use strict';

  const GLOSS_LIMIT = 240;
  const LABEL_LIMIT = 32;
  const NOTE_LIMIT = 400;
  const DIRECTIONAL = ['rests-on', 'illustrates', 'relaxes', 'objects', 'specializes'];
  const KINDS = ['rests-on', 'illustrates', 'contrasts', 'relaxes', 'corresponds', 'objects', 'specializes', 'refers'];

  const coordinateId = (s) => s && (s.coord_id || s.placement_id);
  const parentId = (s) => s.parent_coord_id ?? s.parent_id;
  const slotOf = (s) => s.slot ?? s.ordinal ?? 0;

  function repeatCounts(stations) {
    const counts = new Map();
    for (const s of stations) if (s.card_id) counts.set(s.card_id, (counts.get(s.card_id) || 0) + 1);
    return counts;
  }

  /**
   * The stations of one tree in reading order with their depth: the root at 0, the root's Direct
   * chain as top-level peers at 1, each Side branch one deeper than its parent and its own Direct
   * chain at the same depth. `stations` are `get_connection_tree` placements (any order).
   */
  function outline(stations) {
    const byId = new Map(stations.map((s) => [coordinateId(s), s]));
    const repeats = repeatCounts(stations);
    const direct = new Map();
    const sides = new Map();
    let rootId = null;
    for (const s of stations) {
      const parent = parentId(s);
      if (s.edge === 'root') rootId = coordinateId(s);
      else if (s.edge === 'direct') direct.set(parent, coordinateId(s));
      else if (s.edge === 'side') {
        if (!sides.has(parent)) sides.set(parent, []);
        sides.get(parent).push(s);
      }
    }
    for (const list of sides.values()) list.sort((a, b) => slotOf(a) - slotOf(b));
    const rows = [];
    const seen = new Set();
    const row = (s, depth) => ({ ...s, depth, repeatCount: repeats.get(s.card_id) || 1, isFiling: Boolean(s.is_filing) });
    const walkChain = (id, depth) => {
      // A Direct chain stays at one depth; each station's Side branches go one deeper.
      let at = id;
      while (at && !seen.has(at)) {
        seen.add(at);
        const station = byId.get(at);
        if (!station) break;
        rows.push(row(station, depth));
        for (const side of sides.get(at) || []) walkChain(coordinateId(side), depth + 1);
        at = direct.get(at);
      }
    };
    if (rootId) {
      seen.add(rootId);
      rows.push(row(byId.get(rootId), 0));
      walkChain(direct.get(rootId), 1);
      for (const side of sides.get(rootId) || []) walkChain(coordinateId(side), 1);
    }
    // Anything unreachable (should not exist) still shows, last, so nothing is hidden.
    for (const s of stations) if (!seen.has(coordinateId(s))) rows.push({ ...row(s, 1), orphan: true });
    return rows;
  }

  /** How many connections touch each station. */
  function counts(connections) {
    const n = new Map();
    for (const c of connections || []) {
      for (const end of [coordinateId(c.from), coordinateId(c.to)]) {
        if (end) n.set(end, (n.get(end) || 0) + 1);
      }
    }
    return n;
  }

  /**
   * The connections the Map draws: by default only those incident to the focused station; with
   * `overlay` all of them. Each carries its role relative to the focus.
   */
  function focusEdges(connections, focusId, overlay) {
    const out = [];
    for (const c of connections || []) {
      const from = coordinateId(c.from);
      const to = coordinateId(c.to);
      const touches = from === focusId || to === focusId;
      if (!overlay && !touches) continue;
      let role = 'other';
      if (touches) role = c.direction === 'neutral' ? 'neutral' : (from === focusId ? 'outgoing' : 'incoming');
      out.push({ ...c, role });
    }
    return out;
  }

  /** Split one station's connections into incoming, outgoing and neutral lists. */
  function panel(connections, focusId) {
    const lists = { incoming: [], outgoing: [], neutral: [] };
    for (const c of focusEdges(connections, focusId, false)) lists[c.role].push(c);
    return lists;
  }

  /** The plain provenance label of an edge drawn on the Map or in the Reader. */
  function provenance(edge) {
    if (edge && edge.provenance) return edge.provenance;
    if (edge && edge.carrier) return `In the Card · ${edge.carrier}`;
    return 'In this tree';
  }

  /** A directed assertion reads as a sentence; a neutral pair has no arrow and no claim. */
  function sentence(edge) {
    const from = (edge.from && edge.from.title) || '';
    const to = (edge.to && edge.to.title) || '';
    const predicate = edge.relation_label || edge.relation_kind || (edge.direction === 'directed' ? 'connects to' : '');
    if (edge.direction === 'directed') return `${from} ${predicate} ${to}`.replace(/\s+/g, ' ').trim();
    return predicate ? `${from} — ${predicate} — ${to}` : `${from} — ${to}`;
  }

  /** The labels already used in a tree, most used first, for suggestion. */
  function labelSuggestions(connections) {
    const n = new Map();
    for (const c of connections || []) if (c.relation_label) n.set(c.relation_label, (n.get(c.relation_label) || 0) + 1);
    return [...n.entries()].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0])).map(([label]) => label);
  }

  /**
   * Check a new connection the way the server does, before sending it: a label of 1–32 Unicode
   * scalar values on one line, a note of at most 400, no `[[…]]`, and a directional kind needs a
   * direction. Returns `{ ok, error }`.
   */
  function checkConnection(input) {
    const label = input.relation_label == null ? '' : String(input.relation_label).trim();
    const note = input.note == null ? '' : String(input.note).trim();
    if (Array.from(label).length > LABEL_LIMIT) return { ok: false, error: `a label is at most ${LABEL_LIMIT} characters` };
    if (/[\r\n]/.test(label)) return { ok: false, error: 'a label is one line' };
    if (Array.from(note).length > NOTE_LIMIT) return { ok: false, error: `a note is at most ${NOTE_LIMIT} characters` };
    if (label.includes('[[') || note.includes('[[')) return { ok: false, error: 'labels and notes are plain text; cite Cards in a Card body' };
    if (input.relation_kind && !KINDS.includes(input.relation_kind)) return { ok: false, error: `unknown kind ${input.relation_kind}` };
    if (input.relation_kind && DIRECTIONAL.includes(input.relation_kind) && input.direction !== 'directed') {
      return { ok: false, error: `${input.relation_kind} has a direction: choose directed` };
    }
    return { ok: true, error: null };
  }

  /** A gloss as typed: at most 240 scalar values on one line, no Links; blank clears it. */
  function checkGloss(raw) {
    const text = raw == null ? '' : String(raw).trim();
    if (!text) return { ok: true, gloss: null };
    if (Array.from(text).length > GLOSS_LIMIT) return { ok: false, error: `a gloss is at most ${GLOSS_LIMIT} characters` };
    if (/[\r\n]/.test(text)) return { ok: false, error: 'a gloss is one line' };
    if (text.includes('[[')) return { ok: false, error: 'a gloss is plain text and creates no Link' };
    return { ok: true, gloss: text };
  }

  /** The two copy actions: the Card's citation (handle when it has one) and the station bookmark. */
  function citation(station) {
    return station && station.citation ? station.citation : `[[${station.home_address}]]`;
  }

  function bookmark(station) {
    const label = (station.title || station.coord || 'station').replace(/[\[\]]/g, '');
    return `[${label}](place:${coordinateId(station)})`;
  }

  /** The station route uses the occurrence's stable ID. */
  function stationHash(placementId) {
    return '#/place/' + encodeURIComponent(placementId);
  }

  function treeHash(handle) {
    return '#/conn/' + encodeURIComponent(handle);
  }

  /** Parse a page hash into `{ kind: 'place'|'conn'|'card'|'root', value }`. */
  function parseHash(hash) {
    const m = /^#\/(place|conn|card)\/(.+)$/.exec(hash || '');
    if (!m) return { kind: 'root', value: null };
    return { kind: m[1], value: decodeURIComponent(m[2]) };
  }

  /** The portal line of a mounted tree root: one node, never expanded. */
  function portalLabel(station) {
    if (!station || !station.portal) return null;
    const what = station.portal.role === 'literature' ? 'Book' : station.portal.role === 'connection' ? 'Connection tree' : 'Topic';
    return `${what} · ${station.portal.cards} cards`;
  }

  /** The gloss-review lines of a plan answer, for the dialog. */
  function glossReview(plan) {
    return ((plan && plan.effects && plan.effects.gloss_review) || []).map((r) => ({
      placement_id: coordinateId(r), coord: r.coord, gloss: r.gloss,
    }));
  }

  /** Mark the exact invoking macro in a carrier body: [before, macro, after] by UTF-8 byte range. */
  function markByBytes(body, range) {
    const bytes = new TextEncoder().encode(body);
    const dec = new TextDecoder();
    const [start, end] = range;
    return [dec.decode(bytes.slice(0, start)), dec.decode(bytes.slice(start, end)), dec.decode(bytes.slice(end))];
  }

  // ------------------------------------------------------------ one Map for every tree role
  // A Connection tree is drawn on the same desk as a Topic or Literature tree: its stations are
  // index cards in the same focus lens. Cards pulled from different drawers keep the colour of their
  // drawer: each home tree has a stable hue, from a palette that leaves out the pointer's gold
  // and the Link's blue. Connection trees use the Literature colour by default.

  const CONNECTION_ADDRESS =
    /^(?<handle>(?:(?<key>[A-Za-z][A-Za-z0-9_-]{0,127})|(?<topic>0|[1-9]\d*)|~(?<parent>[1-9]\d*))?~(?<tree>[1-9]\d*))(?:#(?<card>[1-9]\d*)|\/(?<path>0|[1-9]\d*(?:\|(?:[1-9]\d*|[a-z]+))*))?$/;
  const RESERVED_KEY = /^(?:CON|PRN|AUX|NUL|COM[1-9]|LPT[1-9])$/i;
  const MAX_I64 = 9223372036854775807n;

  function connectionAddress(address) {
    const parts = CONNECTION_ADDRESS.exec(address)?.groups;
    if (!parts || RESERVED_KEY.test(parts.key ?? '')) return null;
    for (const number of [parts.topic, parts.parent, parts.tree, parts.card]) {
      if (number !== undefined && BigInt(number) > MAX_I64) return null;
    }
    return parts;
  }

  /** The tree of a Card or station, including an attached handle such as `Hart1995~1#4`. */
  function treeOf(address) {
    const text = String(address ?? '');
    const key = text.split('/', 1)[0];
    return connectionAddress(text)?.handle ?? (key.includes('~') ? text : key.split('|', 1)[0]);
  }

  /** A tree's role from its id: a handle, a Topic number, or a Citation key. */
  function roleOf(tree) {
    const text = String(tree ?? '');
    return connectionAddress(text) ? 'connection' : /^(?:0|[1-9]\d*)(?:[/|]|$)/.test(text) ? 'topic' : 'literature';
  }

  // OKLCH hues: lime, green, teal, cyan, sky, indigo, violet, plum, rose. Gold (the pointer, ~85)
  // and blue (a Link, ~255) stay out, and so do the red and orange beside the Literature colour
  // (~36), which is a Connection tree's own: no mounted tree is mistaken for the tree's own Cards.
  const PALETTE = [112, 140, 164, 190, 214, 280, 300, 328, 354];
  const OWN_HUE = 36;

  /** The default OKLCH hue of a tree, using the same FNV-1a hash as the service. */
  function treeHue(treeId, role) {
    if ((role || roleOf(treeId)) === 'connection') return OWN_HUE;
    let hash = 2166136261;
    for (const byte of new TextEncoder().encode(String(treeId ?? '').toLowerCase())) {
      hash ^= byte;
      hash = Math.imul(hash, 16777619) >>> 0;
    }
    return PALETTE[hash % PALETTE.length];
  }

  /**
   * A tree as the Map draws it: one Card summary per station, keyed by Coordinate ID, with
   * the outline fields (`parent`, `edge`), the tree connections as `links` (a neutral connection
   * runs both ways) and `inbound` counts, and `station`: the home address, home tree, role, hue,
   * origin, status, gloss and portal of what stands there.
   */
  function mapTree(raw) {
    const styles = raw?.styles || {};
    const stations = outline(raw?.coordinates || raw?.placements || []);
    const byId = new Map(stations.map((s) => [coordinateId(s), s]));
    const coordOf = (id) => (byId.has(id) ? byId.get(id).coord : null);
    const out = new Map();
    const inn = new Map();
    const add = (map, key, value) => {
      if (!map.has(key)) map.set(key, []);
      if (!map.get(key).includes(value)) map.get(key).push(value);
    };
    for (const e of raw?.connections || []) {
      const a = coordOf(coordinateId(e.from));
      const b = coordOf(coordinateId(e.to));
      if (!a || !b || a === b) continue;
      add(out, a, b); add(inn, b, a);
      if (e.direction !== 'directed') { add(out, b, a); add(inn, a, b); }
    }
    const own = raw?.tree;
    const kind = raw?.role || raw?.tree_role || 'connection';
    let root = null;
    const byCoord = new Map();
    const cards = stations.map((s) => {
      if (s.edge === 'root') root = s.coord;
      const home = s.home_address || '';
      const live = s.status !== 'missing';
      const homeTree = s.edge === 'root' ? own : ((live && s.home_tree_key) || treeOf(home));
      const homeTreeId = (live && s.home_tree_id) || null;
      const role = s.home_role || roleOf(homeTree);
      const hue = (live ? s.home_hue : null) ?? treeHue(homeTreeId || homeTree, role);
      const foreign = live && (homeTreeId && raw.tree_id ? homeTreeId !== raw.tree_id : Boolean(homeTree && own && homeTree !== own));
      const id = coordinateId(s);
      const styleIds = Array.isArray(s.style_ids) ? s.style_ids.filter((id) => typeof id === 'string') : [];
      const stationStyles = styleIds.map((id) => Object.hasOwn(styles, id) ? styles[id] : null).filter(Boolean);
      const treeStyleId = s.tree_style_id ?? null;
      const treeStyle = treeStyleId && Object.hasOwn(styles, treeStyleId) ? styles[treeStyleId] ?? null : null;
      byCoord.set(s.coord, id);
      return {
        address: s.coord,
        parent: parentId(s) ? coordOf(parentId(s)) : null,
        edge: s.edge,
        slot: slotOf(s),
        // An untitled root (its title is its own handle) reads as untitled (D2).
        title: s.edge === 'root' && (raw.untitled || s.title === own) ? '' : (s.title || home),
        type: s.type || 'idea',
        facet: s.facet ?? null,
        emphasis: s.emphasis ?? null,
        level: s.level ?? null,
        form: s.form ?? null,
        excerpt: s.excerpt || '',
        links: out.get(s.coord) || [],
        kinds: {},
        inbound: (inn.get(s.coord) || []).length,
        kind: s.edge === 'root' ? kind : undefined,
        station: {
          id, home, tree: homeTree, role, hue, foreign,
          cardId: s.card_id, styleIds, styles: stationStyles, treeStyle, treeStyleId,
          homeTreeId, homeTreeKey: homeTree,
          canStyleCard: s.can_style_card, canStyleTree: s.can_style_tree,
          origin: s.edge === 'root' ? 'root' : s.origin || 'mount', status: s.status || 'live',
          gloss: s.gloss || '', portal: s.portal || null, places: s.places ?? s.repeatCount,
          repeatCount: s.repeatCount, isFiling: s.isFiling,
        },
      };
    });
    return { tree: kind === 'connection' ? 'conn:' + own : own, handle: own, kind, title: raw?.title || own, root, cards, byId, byCoord, inbound: inn };
  }

  /** The focus the Map lays out at one station: its coordinate and its connections as Links. */
  function focusCard(map, coord) {
    const id = map.byCoord?.get(coord) ?? (map.byId?.has(coord) ? coord : map.byCoord?.get(map.root)) ?? map.outline?.root;
    const row = map.byId?.get(id);
    const card = map.outline?.card?.get(id) ?? (row?.links ? row : null)
      ?? map.cards?.find((c) => c.address === (row?.coord ?? coord)) ?? map.cards?.find((c) => c.address === map.root);
    const address = card ? card.address : coord;
    const pathOf = (key) => map.byId?.get(key)?.coord ?? key;
    const near = map.inbound?.get(address) ?? [...new Set((map.outline?.incidentEdges?.get(id) || []).flatMap((edge) => {
      const from = edge.from_coord_id ?? edge.from_placement_id ?? coordinateId(edge.from);
      const to = edge.to_coord_id ?? edge.to_placement_id ?? coordinateId(edge.to);
      return to === id ? [pathOf(from)] : edge.direction !== 'directed' && from === id ? [pathOf(to)] : [];
    }))];
    return {
      address, tree: map.tree, model: null,
      outbound: (card?.links || []).map((at) => ({ address: pathOf(at) })),
      inbound: near.map((at) => ({ address: at })),
      inbound_near: near,
    };
  }

  // ------------------------------------------------------------ the projection (D4)
  // A Connection tree is a structure in a higher dimension; the Topic or Literature tree being read
  // is a plane. `crossings` (the tree answer's field, `connection::crossings`) names, per crossing
  // tree, its stations in the plane, its lines in the plane and its exits. These rules choose what
  // the Map draws: the lines that touch the focus or the hovered Card, or every line with the
  // Crossings switch on, each line once even when two trees draw the same pair.

  /** Every projection line of every crossing tree, each with its tree and a key unique in the page. */
  function projectionLines(crossings) {
    const out = [];
    for (const [tree, cross] of Object.entries(crossings || {})) {
      const targets = new Map((cross?.stations || []).map((s) => [coordinateId(s), s.target_coord_ids]));
      const used = new Map();
      for (const line of (cross && cross.lines) || []) {
        const fromId = line.from_coord_id || line.from_placement_id || line.from;
        const toId = line.to_coord_id || line.to_placement_id || line.to;
        if (!fromId || !toId || fromId === toId) continue;
        const fromKey = line.from_coord_id || line.from_placement_id || line.from_coord || fromId;
        const toKey = line.to_coord_id || line.to_placement_id || line.to_coord || toId;
        const key = JSON.stringify([tree, line.kind, fromKey, toKey, line.connection_id]);
        const occurrence = used.get(key) || 0;
        used.set(key, occurrence + 1);
        out.push({
          ...line, tree, treeId: cross.tree_id, title: cross.title || '', key: `x${key}|${occurrence}`, fromId, toId,
          fromTargets: targets.get(fromId) || [], toTargets: targets.get(toId) || [],
        });
      }
    }
    return out;
  }

  // Both endpoint buckets use the full projection's order.
  const projectionOrder = new WeakMap();
  const compareExitTrees = (a, b) => a.tree.localeCompare(b.tree, undefined, { numeric: true });
  const exitStationId = (station) => station.coord_id ?? station.placement_id;

  function addToBucket(map, key, value) {
    if (!map.has(key)) map.set(key, []);
    map.get(key).push(value);
  }

  function indexCrossingStations(crossings) {
    const stationsById = new Map();
    const exitsByTarget = new Map();
    for (const [tree, cross] of Object.entries(crossings || {})) {
      const exits = new Map();
      const counts = cross?.exits_by_coord;
      let projected = false;
      for (const station of cross?.stations || []) {
        stationsById.set(coordinateId(station), { ...station, tree, tree_id: cross.tree_id });
        if (!counts || !Array.isArray(station.target_coord_ids)) continue;
        projected = true;
        const id = exitStationId(station);
        const n = counts?.[id] ?? 0;
        if (!(n > 0)) continue;
        for (const target of new Set(station.target_coord_ids)) {
          if (!exits.has(target)) exits.set(target, { tree, n: 0, stations: [] });
          const entry = exits.get(target);
          entry.n += n;
          entry.stations.push(id);
        }
      }
      if (!projected) {
        const legacy = cross?.exits;
        const targets = new Set([...Object.keys(counts || {}), ...Object.keys(legacy || {})]);
        for (const target of targets) {
          const n = counts?.[target] ?? legacy?.[target];
          if (n) exits.set(target, { tree, n });
        }
      }
      for (const [target, entry] of exits) {
        // Keep the Tree ID accessible and preserve the original serialized exit shape.
        if (cross.tree_id !== undefined) Object.defineProperty(entry, 'tree_id', { value: cross.tree_id });
        addToBucket(exitsByTarget, target, entry);
      }
    }
    for (const exits of exitsByTarget.values()) exits.sort(compareExitTrees);
    return { exitsByTarget, stationsById };
  }

  /** Lines keep their lanes across the full projection, with buckets in that same order. */
  function crossingIndex(crossings) {
    const all = projectionLines(crossings);
    const lanes = new Map();
    const byEnd = new Map();
    const byTreeId = new Map();
    for (const [order, line] of all.entries()) {
      line.order = order;
      const pair = [line.from || line.fromId, line.to || line.toId].sort().join('\u0001');
      line.lane = lanes.get(pair) || 0;
      lanes.set(pair, line.lane + 1);
      projectionOrder.set(line, order);
      addToBucket(byTreeId, line.treeId, line);
      // The Map resolves plane occurrences from the target IDs or from the paths in `from` and `to`.
      // `from_coord` and `to_coord` label stations in the crossing tree for the tooltip.
      const ends = new Set([line.from, line.to, line.from_coord_id, line.to_coord_id, line.fromId, line.toId,
        ...line.fromTargets, ...line.toTargets, ...(line.target_coord_ids || [])]);
      for (const end of ends) {
        if (end) addToBucket(byEnd, end, line);
      }
    }
    return { all, byEnd, byTreeId, ...indexCrossingStations(crossings) };
  }

  /** Union of lines incident to a drawn Coordinate ID or path, in full projection order. */
  function crossingCandidates(crossings, drawnIds, pathOf, sourceTreeId) {
    const index = crossings && crossings.byEnd ? crossings : crossingIndex(crossings);
    const source = sourceTreeId ? index.byTreeId.get(sourceTreeId) || [] : null;
    if (source?.length === 0) return [];
    const seen = new Set();
    const out = [];
    const collect = (key) => {
      if (!key) return;
      const bucket = index.byEnd.get(key);
      if (!bucket) return;
      for (const line of bucket) {
        if (sourceTreeId && line.treeId !== sourceTreeId) continue;
        if (seen.has(line)) continue;
        seen.add(line);
        out.push(line);
      }
    };
    for (const id of drawnIds || []) {
      collect(id);
      const path = typeof pathOf === 'function' ? pathOf(id) : null;
      if (path && path !== id) collect(path);
    }
    out.sort((a, b) => (a.order ?? projectionOrder.get(a) ?? 0) - (b.order ?? projectionOrder.get(b) ?? 0));
    return out;
  }

  /**
   * The projection lines the Map draws now: with `all` every line; otherwise those that touch the
   * focused or the hovered address or Coordinate ID, each once. An optional source Tree ID
   * filters the visible lines after their lanes have been assigned in the full index.
   */
  function visibleCrossings(crossings, focus, hovered, all, sourceTreeId) {
    const index = crossings && crossings.byEnd ? crossings : crossingIndex(crossings);
    const source = sourceTreeId ? index.byTreeId.get(sourceTreeId) || [] : null;
    if (all) return source ?? index.all;
    if (source?.length === 0) return source;

    const focused = index.byEnd.get(focus) || [];
    const hovering = (hovered && index.byEnd.get(hovered)) || [];
    const visible = [];
    let i = 0;
    let j = 0;
    while (i < focused.length || j < hovering.length) {
      const first = focused[i];
      const second = hovering[j];
      let line;
      if (!second || (first && projectionOrder.get(first) <= projectionOrder.get(second))) {
        line = first;
        i++;
        if (first === second) j++;
      } else {
        line = second;
        j++;
      }
      if (!sourceTreeId || line.treeId === sourceTreeId) visible.push(line);
    }
    return visible;
  }

  /** How a projection line reads in its tooltip: its tree, what it is, and its hops outside. */
  function crossingText(line) {
    const tree = line.title ? `${line.tree} · ${line.title}` : line.tree;
    if (line.kind === 'connection') {
      const word = line.relation_label || line.relation_kind || (line.direction === 'directed' ? 'connects to' : 'connected');
      return `In ${tree}: ${line.from_coord} ${line.direction === 'directed' ? '→' : '—'} ${line.to_coord} · ${word}`;
    }
    const how = line.edge === 'side' ? 'a Side branch of' : 'after';
    const through = line.hops ? ` · through ${line.hops} station${line.hops === 1 ? '' : 's'} outside this tree` : '';
    return `In ${tree}: ${line.to_coord} stands ${how} ${line.from_coord}${through}`;
  }

  /** Exits at a plane occurrence, with the crossing station IDs that project onto it. */
  function exitsAt(crossings, addressOrCoordId) {
    if (crossings?.exitsByTarget) return crossings.exitsByTarget.get(addressOrCoordId) || [];
    const out = [];
    for (const [tree, cross] of Object.entries(crossings || {})) {
      const projected = (cross?.stations || []).filter((s) => Array.isArray(s.target_coord_ids));
      if (cross?.exits_by_coord && projected.length) {
        const stations = projected.filter((s) => s.target_coord_ids.includes(addressOrCoordId))
          .map(exitStationId)
          .filter((id) => (cross.exits_by_coord?.[id] ?? 0) > 0);
        const n = stations.reduce((total, id) => total + (cross.exits_by_coord?.[id] ?? 0), 0);
        if (n > 0) out.push({ tree, n, stations });
        continue;
      }
      const n = cross?.exits_by_coord?.[addressOrCoordId] ?? cross?.exits?.[addressOrCoordId];
      if (n) out.push({ tree, n });
    }
    return out.sort(compareExitTrees);
  }

  /** A tree's name in a list: its title, or its handle when the root is untitled. */
  function treeLabel(tree) {
    if (!tree) return '';
    return tree.untitled || !tree.title ? `${tree.tree} (untitled)` : tree.title;
  }

  /** Several Cards typed into one Mount: split on spaces, commas, semicolons and new lines. */
  function mountTargets(text) {
    const seen = new Set();
    const out = [];
    for (const part of String(text || '').split(/[\s,;，；]+/)) {
      const at = part.trim();
      if (at && !seen.has(at)) { seen.add(at); out.push(at); }
    }
    return out;
  }

  return {
    GLOSS_LIMIT, LABEL_LIMIT, NOTE_LIMIT, KINDS, DIRECTIONAL,
    projectionLines, crossingIndex, crossingCandidates, visibleCrossings, crossingText, exitsAt, treeLabel, mountTargets,
    outline, counts, focusEdges, panel, provenance, sentence, labelSuggestions,
    checkConnection, checkGloss, citation, bookmark, stationHash, treeHash, parseHash,
    portalLabel, glossReview, markByBytes,
    PALETTE, OWN_HUE, treeOf, roleOf, treeHue, mapTree, focusCard,
  };
});
