/* zt portable export — the service, answered in the page.
 *
 * A portable export runs the real GUI (`app.js`, `app.css`, every view) with no service behind it.
 * The page's one way out is `api()`; this module answers the same `/api/*` routes from `cards.json`,
 * in the same shapes, and refuses what needs the service with one sentence the page shows. It is
 * DOM-free, and like `layout.js` it also loads as CommonJS, for its tests.
 */
((root, factory) => {
  const api = factory();
  if (typeof module === 'object' && module.exports) module.exports = api;
  else root.ZtPortableRules = api;
})(typeof self !== 'undefined' ? self : this, () => {
  'use strict';

  const FORMAT = 'zt-portable-export';
  const VERSIONS = [2, 3, 4];
  const INBOUND_HEAD = 50;
  const SEARCH_LIMIT = 80;
  const SNIPPET = 40;

  /** The one sentence every unsupported function shows. */
  const notice = (what) => `${what} is not available in the portable version.`;
  const elsewhere = (address) => `Card \`${address}\` is not in this portable export.`;

  // What each route that needs the service is called on screen.
  const REFUSED = {
    ask: 'Ask the box',
    batch: 'Changing the tree',
    create: 'Writing a Card',
    delete: 'Deleting a Card',
    edit: 'Editing a Card',
    export: 'Exporting a tree',
    'hub/check': 'Filing a hub',
    'hub/draft': 'Filing a hub',
    insert: 'Inserting a Card',
    literature: 'Writing a Literature Card',
    'literature/check': 'Writing a Literature Card',
    'literature/type': 'Changing the Literature type',
    locks: 'Tree Locks',
    metadata: 'Editing a Card',
    move: 'Moving a Card',
    render: 'The writing desk',
    reply: 'Reply',
    shutdown: 'Stopping the service',
    stop: 'Stopping the service',
  };

  /** Why a parsed file is no export this reader opens, or `null` when it is one. */
  function refusal(data) {
    if (!data || data.format !== FORMAT) return 'This file is not a ZET export.';
    if (!VERSIONS.includes(data.version) || (data.version === 3 && !data.connection_tree)) {
      return `This export has version ${data.version}; this page reads versions 2, 3, and 4.`;
    }
    if (!Array.isArray(data.cards) || !data.cards.length) return 'This export holds no Cards.';
    return null;
  }

  /** The body of an authored text: everything under its `# title` line. */
  function bodyOf(text) {
    return (text || '').replace(/^\s*#[^\n]*\n*/, '').trim();
  }

  /** Stored text as a reader sees it: a Term link reads as its label. */
  function visibleText(text) {
    return bodyOf(text).replace(/\[\[([^\[\]\n@]*)@[^\[\]\n]*\]\]/g, '$1');
  }

  const workspaceOf = (ix, card) => card.workspace ?? ix.data.tree.workspace;
  const isOrdinary = (card, target, terms, mixed) =>
    !terms.has(target) || mixed.has(target) || Object.hasOwn(card.kinds || {}, target);

  /** Everything the routes read, made once when an export opens. */
  function open(data) {
    const byAddress = new Map(data.cards.map((card) => [card.address, card]));
    const outside = new Map((data.outside || []).map((row) => [row.address, row]));
    const direct = new Map();
    const sides = new Map();
    const refers = new Map();
    const uses = new Map();
    const add = (map, key, value) => {
      if (!map.has(key)) map.set(key, []);
      map.get(key).push(value);
    };
    for (const card of data.cards) {
      if (card.edge === 'side') add(sides, card.parent, card.address);
      else if (card.edge === 'direct') direct.set(card.parent, card.address);
      const terms = new Set(card.term_use_targets || []);
      const mixed = new Set(card.ordinary_and_term || []);
      for (const target of new Set(card.links || [])) {
        if (target === card.address || !byAddress.has(target)) continue;
        if (terms.has(target)) add(uses, target, card.address);
        if (isOrdinary(card, target, terms, mixed)) add(refers, target, card.address);
      }
    }
    const inboundCount = (address) => new Set([...(refers.get(address) || []), ...(uses.get(address) || [])]).size;
    const summaries = data.cards.map((card) => {
      const { text, html, bibtex, hubs, broken, models, model, outbound, ...summary } = card;
      // A Card can keep its own Workspace when it appears in another tree.
      return { ...summary, tree: data.tree.id, workspace: card.workspace ?? data.tree.workspace, inbound: inboundCount(card.address), lock: null, pinned_by: [] };
    });
    const summaryByAddress = new Map(summaries.map((summary) => [summary.address, summary]));
    const search = data.cards.map((card) => {
      const text = visibleText(card.text);
      return { card, text, foldedTitle: (card.title || '').toLowerCase(), foldedText: text.toLowerCase() };
    });
    return { data, byAddress, outside, direct, sides, refers, uses, summaries, summaryByAddress, search, spreads: { current: null, spreads: [] } };
  }

  function reference(ix, address) {
    const card = ix.byAddress.get(address);
    const title = card ? card.title : ix.outside.get(address)?.title ?? '';
    return { address, title, workspace: card ? workspaceOf(ix, card) : null, lock: null, pinned_by: [] };
  }

  function outbound(ix, card) {
    // The exporter records each target's first authored occurrence, including its form and label.
    if (Array.isArray(card.outbound)) return card.outbound;
    const terms = new Set(card.term_use_targets || []);
    const live = new Set(card.links || []);
    return [...new Set([...live, ...(card.broken || [])])].map((address) => {
      const broken = !live.has(address);
      const { title, workspace } = broken ? { title: '', workspace: null } : reference(ix, address);
      const row = { address, title, workspace, broken };
      if (terms.has(address)) {
        row.kind = 'term';
        row.label = ix.byAddress.get(address)?.term ?? row.title;
      }
      return row;
    });
  }

  function termFacts(ix, card) {
    if (card.type !== 'term') return null;
    const list = card.term_list && ix.byAddress.has(card.term_list)
      ? { address: card.term_list, title: ix.byAddress.get(card.term_list).title }
      : null;
    return { role: card.term_role || 'unfiled', list };
  }

  /** The model answer of one Card: each model is stored once, and only this order is the Card's. */
  function modelOf(ix, card, via) {
    if (card.model !== undefined) return card.model;
    const heads = card.models;
    if (!heads || !heads.length) return null;
    const chosen = heads.includes(via) ? via : heads[0];
    const stored = ix.data.models?.[chosen];
    if (!stored) return null;
    const order = [chosen, ...heads.filter((head) => head !== chosen)];
    return {
      ...stored,
      models: order.map((head) => ({ address: head, title: ix.byAddress.get(head)?.title ?? '' })),
      facet: card.facet ?? null,
      emphasis: card.emphasis ?? null,
    };
  }

  function cardAnswer(ix, address, query) {
    const card = ix.byAddress.get(address);
    if (!card) return { status: 400, body: { error: elsewhere(address) } };
    const refer = ix.refers.get(address) || [];
    const used = ix.uses.get(address) || [];
    const inboundAll = [...new Set([...refer, ...used])].sort();
    const all = query.get('inbound') === 'all';
    const head = (list) => (all ? list : list.slice(0, INBOUND_HEAD));
    const sides = ix.sides.get(address) || [];
    const answer = {
      address,
      tree: ix.data.tree.id,
      workspace: workspaceOf(ix, card),
      kind: card.kind,
      type: card.type,
      term: card.term ?? null,
      term_facts: termFacts(ix, card),
      facet: card.facet ?? null,
      emphasis: card.emphasis ?? null,
      level: card.level ?? null,
      form: card.form ?? null,
      model: modelOf(ix, card, query.get('via')),
      hubs: card.hubs || [],
      context: card.edge === 'root' ? 'tree-root' : 'regular',
      title: card.title,
      body: bodyOf(card.text),
      authored_fingerprint: '',
      restatement: Boolean(card.restatement),
      statement_fingerprint: '',
      html: card.html,
      bibtex: card.bibtex ?? null,
      citation_key: card.kind === 'literature' ? address : null,
      literature_type: card.literature_type ?? null,
      parent: ix.byAddress.has(card.parent) ? reference(ix, card.parent) : null,
      direct: ix.direct.has(address) ? reference(ix, ix.direct.get(address)) : null,
      sides: (query.get('sides') === 'all' ? sides : sides.slice(0, 1)).map((at) => reference(ix, at)),
      sides_count: sides.length,
      inbound: head(inboundAll).map((at) => reference(ix, at)),
      inbound_count: inboundAll.length,
      inbound_near: inboundAll.length <= 16 ? inboundAll : null,
      reverse_links: head(refer).map((at) => reference(ix, at)),
      reverse_count: refer.length,
      term_uses: head(used).map((at) => ({ ...reference(ix, at), label: card.term ?? card.title })),
      term_use_count: used.length,
      outbound: outbound(ix, card),
      lock: null,
      pinned_by: [],
      writable: true,
    };
    if (query.get('text')) answer.text = card.text;
    if (query.get('places') === '1') answer.places = placesOf(ix, card, address);
    return { status: 200, body: answer };
  }

  /** Every coordinate of one packaged Card, as `/api/card?places=1` and `/api/places` answer it. */
  function placesOf(ix, card, address) {
    const coordTree = connectionTree(ix);
    return coordTree
      ? coordTree.coordinates.filter((place) => place.status === 'live'
        && (place.home_address === address || (card.card_id != null && place.card_id === card.card_id)))
      : [{ coord_id: address, coord: address, tree: ix.data.tree.id, tree_role: ix.data.tree.kind,
          is_filing: true, can_edit_coordinate: false, status: 'live' }];
  }

  /** `/api/places?ats=…`: the coordinates of each packaged Card; a Card outside the package has none. */
  function placesAnswer(ix, query) {
    const places = {};
    for (const at of (query.get('ats') || '').split(',').filter(Boolean)) {
      const card = ix.byAddress.get(at);
      places[at] = card ? placesOf(ix, card, at) : [];
    }
    return { archive_revision: ix.data.exported?.archive_revision ?? 0, places };
  }

  function treeRow(ix) {
    const { tree, cards } = ix.data;
    const count = (type) => cards.filter((card) => card.type === type).length;
    return {
      ...tree,
      tree: tree.id,
      literature_type: cards[0].literature_type ?? null,
      count: cards.length,
      events: count('event'),
      findings: count('finding'),
      terms: count('term'),
      models: cards.filter((card) => card.type === 'model' && !card.facet).length,
      excerpt: cards[0].excerpt || '',
      locked: false,
      fingerprint: 'portable',
    };
  }

  function sky(ix) {
    const index = new Map(ix.summaries.map((card, i) => [card.address, i]));
    const nodes = ix.summaries.map((card) => {
      const terms = new Set(card.term_use_targets || []);
      const mixed = new Set(card.ordinary_and_term || []);
      const linkIndices = [];
      const termIndices = [];
      for (const target of new Set(card.links || [])) {
        const i = index.get(target);
        if (i === undefined) continue;
        if (terms.has(target)) termIndices.push(i);
        if (isOrdinary(card, target, terms, mixed)) linkIndices.push(i);
      }
      return [0, card.address, index.get(card.parent) ?? null, card.edge, card.inbound, card.title || '', linkIndices, termIndices];
    });
    return { archive_revision: ix.data.exported?.archive_revision ?? 0, trees: [treeRow(ix)], nodes };
  }

  // Numeric slots continue their Direct run. Find the previous exported slip even if several
  // earlier slips in the run are absent from the package.
  function previousInRun(ix, prefix, slot) {
    const previous = prefix + (slot - 1n);
    if (ix.byAddress.has(previous)) return previous;
    let best = 0n;
    let address = null;
    for (const candidate of ix.byAddress.keys()) {
      if (!candidate.startsWith(prefix)) continue;
      const suffix = candidate.slice(prefix.length);
      if (!/^[1-9]\d*$/.test(suffix)) continue;
      const number = BigInt(suffix);
      if (number > best && number < slot) {
        best = number;
        address = candidate;
      }
    }
    return address;
  }

  function nearestAncestor(ix, address) {
    if (!address) return null;
    const parts = /^([^/]+)\/([1-9]\d*(?:\|(?:[1-9]\d*|[a-z]+))*)$/.exec(address);
    if (!parts) {
      const root = /^(~[1-9]\d*)#[1-9]\d*$/.exec(address)?.[1];
      return ix.byAddress.has(root) ? root : null;
    }
    const [, tree, path] = parts;
    const segments = path.split('|');
    while (segments.length) {
      const last = segments.pop();
      const prefix = tree + '/' + (segments.length ? segments.join('|') + '|' : '');
      const slot = /^\d+$/.test(last) ? BigInt(last) : 0n;
      if (slot > 1n) {
        const previous = previousInRun(ix, prefix, slot);
        if (previous) return previous;
      }
      const parent = segments.length ? prefix.slice(0, -1) : /^\d+$/.test(tree) ? tree + '/0' : tree;
      if (ix.byAddress.has(parent)) return parent;
    }
    return null;
  }

  function resolve(ix, query) {
    const ats = query.get('ats');
    if (ats != null) {
      const targets = ats.split(',').filter(Boolean);
      if (targets.length > 400) return { status: 400, body: { error: '`ats` accepts up to 400 targets' } };
      return { status: 200, body: { resolved: Object.fromEntries(targets.map((at) => [at, ix.summaryByAddress.get(at) ?? null])) } };
    }
    const at = query.get('at');
    if (!at) return { status: 400, body: { error: 'missing `at` parameter' } };
    let card = ix.byAddress.get(at);
    let coordId = null;
    if (!card && connectionTree(ix)) {
      const place = at.startsWith('place:') ? ix.byCoordId.get(at.slice(6)) : ix.byCoordPath.get(at);
      if (place) {
        coordId = place.coord_id;
        card = place.status === 'live' ? ix.byAddress.get(place.home_address) : null;
        if (!card) return { status: 200, body: { exists: true, address: at, coord_id: coordId } };
      }
    }
    if (!card) return { status: 200, body: { exists: false, address: at, ancestor: nearestAncestor(ix, at) } };
    const answer = {
      exists: true, address: card.address, workspace: workspaceOf(ix, card),
      title: card.title, kind: card.kind, tree: ix.data.tree.id,
    };
    if (coordId) answer.coord_id = coordId;
    if (query.get('summary') === '1') answer.summary = ix.summaryByAddress.get(card.address);
    return { status: 200, body: answer };
  }

  function overview(ix) {
    const { tree, cards, exported, broken } = ix.data;
    const topics = tree.kind === 'topic' ? 1 : 0;
    const literature = tree.kind === 'literature' ? 1 : 0;
    const workspace = (id) => ({
      id,
      label: id === 'human' ? 'Human' : 'Agent',
      topic_trees: id === tree.workspace ? topics : 0,
      literature_trees: id === tree.workspace ? literature : 0,
      cards: cards.filter((card) => workspaceOf(ix, card) === id).length,
      agent_writable: false,
    });
    return {
      fingerprint: 'portable',
      revision: exported?.archive_revision ?? 0,
      archive_root: `portable export · ${tree.title}`,
      stats: { total: cards.length, topics, regular: Math.max(0, cards.length - topics - literature), literature },
      broken: (broken || []).length,
      workspaces: [workspace('human'), workspace('agent')],
      trees: [treeRow(ix)],
      locks: 'portable',
      features: { search: true, ask: true, reply: true },
    };
  }

  function snippet(text, at) {
    const start = Math.max(0, at - SNIPPET);
    const line = text.slice(start, at + SNIPPET * 2).replace(/\s+/g, ' ').trim();
    return `${start > 0 ? '…' : ''}${line}${at + SNIPPET * 2 < text.length ? '…' : ''}`;
  }

  /**
   * The search tray's answer. Every word must appear: Cards whose title holds them all come first,
   * then the rest, each in reading order; the Workspace and type filters narrow the rows, and the
   * counts beside them keep showing what each filter would find. With no register to rank by, both
   * orders of the tray read this list.
   */
  function search(ix, query) {
    const words = (query.get('q') || '').toLowerCase().split(/\s+/).filter(Boolean);
    const mode = 'plain';
    const none = { mode, results: [], total: 0, workspaces: {}, types: {} };
    if (!words.length) return none;
    const { tree } = ix.data;
    const wanted = query.get('type');
    const wantedWorkspace = query.get('ws');
    const titles = [];
    const bodies = [];
    const types = Object.create(null);
    const workspaces = Object.create(null);
    const row = (card, field, excerpt) => ({
      address: card.address,
      title: card.title,
      kind: card.kind ?? tree.kind,
      type: card.type,
      facet: card.facet ?? null,
      emphasis: card.emphasis ?? null,
      level: card.level ?? null,
      form: card.form ?? null,
      workspace: workspaceOf(ix, card),
      tree: tree.id,
      tree_kind: tree.kind,
      tree_title: tree.title,
      field,
      score: 0,
      snippet: excerpt,
      lock: null,
      pinned_by: [],
    });
    for (const { card, text, foldedTitle, foldedText } of ix.search) {
      const inTitle = words.every((word) => foldedTitle.includes(word));
      const inBody = !inTitle && words.every((word) => foldedTitle.includes(word) || foldedText.includes(word));
      if (!inTitle && !inBody) continue;
      const workspace = workspaceOf(ix, card);
      const typeMatches = !wanted || wanted === 'all' || card.type === wanted;
      const workspaceMatches = !wantedWorkspace || wantedWorkspace === 'all' || workspace === wantedWorkspace;
      if (typeMatches) workspaces[workspace] = (workspaces[workspace] || 0) + 1;
      if (workspaceMatches) types[card.type] = (types[card.type] || 0) + 1;
      if (!typeMatches || !workspaceMatches) continue;
      if (inTitle) titles.push(row(card, 'title', ''));
      else bodies.push(row(card, 'body', snippet(text, Math.max(0, foldedText.indexOf(words[0])))));
    }
    const all = [...titles, ...bodies];
    return { mode, results: all.slice(0, SEARCH_LIMIT), total: all.length, workspaces: { ...workspaces }, types: { ...types } };
  }

  /**
   * The read-only Coordinate view of a v4 tree or v3 Connection tree. Each occurrence has a
   * package-local Coordinate ID, while all occurrences of a live Card share its Card data.
   */
  function connectionTree(ix) {
    const ct = ix.data.connection_tree;
    const stations = ix.data.coordinates ?? ct?.stations;
    if (!stations) return null;
    if (ix.connection) return ix.connection;
    const meta = ix.data.tree;
    const handle = ct?.handle ?? meta.id;
    const role = (address) => /^~/.test(address || '') ? 'connection' : /^\d+(?:\/|$)/.test(address || '') ? 'topic' : 'literature';
    const ordinals = new Map();
    const coordinates = stations.map((s) => {
      const id = s.coord_id ?? s.station ?? s.placement_id;
      const parent = s.parent ?? s.parent_coord_id ?? s.parent_id ?? null;
      let ordinal = null;
      if (s.edge === 'side') {
        const n = (ordinals.get(parent) || 0) + 1;
        ordinals.set(parent, n);
        ordinal = n;
      }
      const missing = s.state === 'missing';
      const slot = s.slot ?? ordinal;
      const home = missing ? null : ix.byAddress.get(s.address);
      const workspace = s.home_workspace === undefined ? (home?.workspace ?? meta.workspace) : s.home_workspace;
      return {
        station: id, coord_id: id, placement_id: id, coord: s.coord,
        card_id: s.card_id ?? (missing ? `missing:${id}` : s.address),
        edge: s.edge, parent, parent_coord_id: parent, parent_id: parent, slot, ordinal: slot,
        is_filing: s.is_filing ?? (s.edge === 'root' || s.origin === 'native'),
        gloss: s.gloss ?? null, host: handle, tree: handle, tree_id: handle, tree_role: meta.kind, host_workspace: meta.workspace,
        address: s.address, title: s.title, state: s.state, status: missing ? 'missing' : 'live',
        home_address: s.address, home_role: role(s.address),
        home_workspace: workspace, origin: s.origin || 'mount',
        can_edit_card: false, can_edit_coordinate: false, can_edit_placement: false, citation: `[[${s.address}]]`,
        bookmark: `place:${id}`, offline_state: missing ? (s.detail || 'Missing mount (deleted in archive)') : 'in-package',
      };
    });
    const byId = new Map(coordinates.map((p) => [p.coord_id, p]));
    ix.byCoordId = byId;
    ix.byCoordPath = new Map(coordinates.map((p) => [p.coord, p]));
    const occurrences = new Map();
    for (const p of coordinates) occurrences.set(p.card_id, (occurrences.get(p.card_id) || 0) + 1);
    for (const p of coordinates) {
      p.places = occurrences.get(p.card_id);
      p.repeat_count = p.places;
    }
    const end = (id) => {
      const p = byId.get(id) || {};
      return { coord_id: id, placement_id: id, coord: p.coord, card_id: p.card_id, title: p.title, status: p.status };
    };
    const connections = (ix.data.connections ?? ct?.connections ?? []).map((c, i) => {
      const from = end(c.from);
      const to = end(c.to);
      const predicate = c.relation_label || c.relation_kind || (c.direction === 'directed' ? 'connects to' : '');
      const sentence = c.direction === 'directed' ? `${from.title} ${predicate} ${to.title}` : (predicate ? `${from.title} — ${predicate} — ${to.title}` : `${from.title} — ${to.title}`);
      return { connection_id: `c${i + 1}`, direction: c.direction, from, to, relation_label: c.relation_label || null, relation_kind: c.relation_kind || null, note: c.note || null, provenance: c.provenance, sentence, state: c.state };
    });
    const rootId = coordinates.find((p) => p.edge === 'root')?.coord_id ?? null;
    const native = coordinates.filter((p) => p.is_filing && p.edge !== 'root').length;
    const mounted = coordinates.filter((p) => !p.is_filing && p.edge !== 'root').length;
    const untitled = meta.kind === 'connection' && meta.title === handle;
    const tree = {
      // An untitled root (its title is its own handle) reads as untitled offline too (D2).
      tree: handle, tree_id: handle, tree_role: meta.kind, title: untitled ? '' : meta.title, untitled,
      workspace: meta.workspace, purpose: ct?.purpose ?? null,
      root_coord_id: rootId, root_placement_id: rootId, coordinates, placements: coordinates,
      total_coordinates: coordinates.length, total_placements: coordinates.length,
      archive_revision: ix.data.exported?.archive_revision ?? 0,
      connections, mounted, native, missing: coordinates.filter((p) => p.status === 'missing').length,
      locked: false, can_edit_tree: false, counts: `${mounted} mounted · ${native} native · ${connections.length} connections`,
    };
    ix.connection = tree;
    return tree;
  }

  /** The read tools of the station view, answered from the package; writes are not offline. */
  function connectionAnswer(ix, request) {
    const tool = request && request.tool;
    const args = (request && request.args) || {};
    const ok = (value) => ({ status: 200, body: value });
    if (tool === 'list_side_mounts') {
      return ok({ at: args.at, mounts: [], retired: true });
    }
    const isConnection = Boolean(ix.data.connection_tree) || ix.data.tree.kind === 'connection';
    if (tool === 'list_connection_trees' && !isConnection) return ok({ trees: [] });
    const tree = connectionTree(ix);
    if (tool === 'list_coordinates' || tool === 'list_placements') {
      const at = String(args.card_id ?? (args.target_coord_id ? `place:${args.target_coord_id}` : args.at) ?? '');
      const bookmark = at.startsWith('place:');
      const resolvedCardId = bookmark
        ? ix.byCoordId?.get(at.slice(6))?.card_id
        : ix.byCoordPath?.get(at)?.card_id ?? at;
      const coordinates = (tree?.coordinates || []).filter((p) =>
        p.card_id === resolvedCardId || (!bookmark && p.status === 'live' && p.home_address === at));
      const [first] = coordinates;
      const home = first ? (first.status === 'live' ? first.home_address : null) : (ix.byAddress.has(at) ? at : null);
      if (tool === 'list_placements' && !first) return ok({ placements: [], home });
      return ok({
        card_id: first?.card_id, home, placements: coordinates, coordinates, places: coordinates.length,
        filing_coord_id: coordinates.find((p) => p.is_filing)?.coord_id ?? null,
        archive_revision: tree?.archive_revision ?? ix.data.exported?.archive_revision ?? 0,
      });
    }
    if (!tree || (tool === 'get_connection_tree' && !isConnection)) {
      return { status: 400, body: { error: tool === 'get_tree_coordinates' ? 'This export holds no Coordinate data.' : 'This export holds no Connection tree.' } };
    }
    switch (tool) {
      case 'list_connection_trees': {
        const { coordinates, placements, connections, ...summary } = tree;
        return ok({ trees: [{ ...summary, connections: connections.length }] });
      }
      case 'get_connection_tree':
      case 'get_tree_coordinates':
        return ok(tree);
      case 'list_connections': {
        const focus = args.coord_id ?? args.placement_id;
        const mine = tree.connections.filter((c) => !focus || c.from.coord_id === focus || c.to.coord_id === focus);
        return ok({ tree: tree.tree, connections: mine });
      }
      default:
        return { status: 409, body: { error: notice('This function'), portable: true } };
    }
  }

  const locksEmpty = () => ({
    locks: [],
    events: [],
    integrity: { faulted: false, faults: [], latched: [] },
  });

  const trimSpreadText = (value) => value.replace(/^\p{White_Space}+|\p{White_Space}+$/gu, '');

  function spreadText(row, field, limit = Infinity) {
    if (typeof row?.[field] !== 'string') throw new Error(`\`${field}\` must be text`);
    const value = trimSpreadText(row[field]);
    if (limit !== Infinity && Array.from(value).length > limit) throw new Error(`\`${field}\` is longer than ${limit} characters`);
    return value;
  }

  function spreadCoord(card, field) {
    const value = card[field];
    if (!Number.isFinite(value)) throw new Error(`\`${field}\` must be a number`);
    const scaled = Math.min(1e6, Math.max(-1e6, value)) * 10;
    return Math.sign(scaled) * Math.round(Math.abs(scaled)) / 10;
  }

  /** The same fields, bounds, and Card stacking order as spread::normalize. */
  function normalizeSpreads(value) {
    if (!Array.isArray(value?.spreads)) throw new Error('spreads must be a list');
    if (value.spreads.length > 64) throw new Error('at most 64 spreads may be kept');
    const ids = new Set();
    const spreads = value.spreads.map((spread) => {
      const id = spreadText(spread, 'id', 40);
      if (!id || ids.has(id)) throw new Error('every spread needs its own id');
      ids.add(id);
      const name = Array.from(spreadText(spread, 'name')).slice(0, 80).join('');
      if (!Array.isArray(spread.cards)) throw new Error("a spread's cards must be a list");
      if (spread.cards.length > 400) throw new Error('a spread holds at most 400 cards');
      const last = new Map();
      for (const card of spread.cards) {
        const at = spreadText(card, 'at', 512);
        if (!at) throw new Error('a card on a spread needs an address');
        // Reinsert a duplicate so the Map orders it by its last position.
        last.delete(at);
        last.set(at, card);
      }
      const cards = Array.from(last, ([at, card]) => ({ at, x: spreadCoord(card, 'x'), y: spreadCoord(card, 'y') }));
      const result = { id, name, cards };
      if (spread.question != null) {
        const question = spreadText(spread, 'question');
        if (Array.from(question).length > 512) throw new Error("a spread's question is longer than 512 characters");
        if (question) result.question = question;
      }
      return result;
    });
    return { current: ids.has(value.current) ? value.current : spreads[0]?.id ?? null, spreads };
  }

  /** Older Portable storage could hold a single Spread named by current. */
  function legacySpreads(value) {
    if (Array.isArray(value?.spreads) && value.spreads.length === 1 && value.spreads[0]?.id === undefined) {
      return { ...value, spreads: [{ ...value.spreads[0], id: value.current }] };
    }
    return value;
  }

  function saveSpreads(ix, body) {
    try {
      for (const field of ['base', 'doc']) {
        if (!Object.hasOwn(body ?? {}, field)) throw new Error(`missing \`${field}\` field`);
      }
      const current = ix.spreads;
      const base = normalizeSpreads(body.base);
      const doc = normalizeSpreads(body.doc);
      const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
      if (same(current, doc)) return { status: 200, body: { ...current } };
      if (!same(current, base)) {
        return { status: 409, body: { code: 'spread_conflict', error: 'spreads changed concurrently; reload or merge against current', current } };
      }
      ix.spreads = doc;
      return { status: 200, body: doc };
    } catch (error) {
      return { status: 400, body: { error: error.message } };
    }
  }

  function restoreSpreads(ix, value) {
    try { ix.spreads = normalizeSpreads(legacySpreads(value)); } catch { /* use the empty document */ }
  }

  /** The answer to one `/api/*` request: `{ status, body }`, exactly as the service sends it. */
  function respond(ix, method, url, body) {
    const parsed = new URL(url, 'http://portable.invalid');
    const route = parsed.pathname.replace(/^\/api\//, '');
    const query = parsed.searchParams;
    const ok = (value) => ({ status: 200, body: value });
    if (method === 'GET') {
      switch (route) {
        case 'ping': return ok({ ok: true });
        case 'overview': return ok(overview(ix));
        case 'graph': return ok({ nodes: ix.summaries });
        case 'resolve': return resolve(ix, query);
        case 'places': return ok(placesAnswer(ix, query));
        case 'sky': return ok(sky(ix));
        case 'tree': {
          const { tree } = ix.data;
          if (query.get('id') !== tree.id) return { status: 400, body: { error: elsewhere(query.get('id')) } };
          const answer = { tree: tree.id, root: tree.root, workspace: tree.workspace, kind: tree.kind, title: tree.title, cards: ix.summaries };
          if (ix.data.version === 4) {
            const view = connectionTree(ix);
            if (view) Object.assign(answer, { coordinates: view.coordinates, connections: view.connections, archive_revision: view.archive_revision });
          }
          return ok(answer);
        }
        case 'card': return cardAnswer(ix, query.get('at'), query);
        case 'search': return ok(search(ix, query));
        case 'spreads': return ok(ix.spreads);
        case 'locks': return ok(locksEmpty());
        case 'broken': return ok({ broken: ix.data.broken || [] });
        case 'distant': return ok({ at: query.get('at'), candidate: null, source: null, excluded: [] });
        case 'artifact': {
          const sha = query.get('sha');
          return ok({ sha256: sha, held: Boolean(ix.data.artifacts?.[sha]), source: null, in_document: null });
        }
        default:
      }
    }
    if (method === 'POST' && route === 'connection') return connectionAnswer(ix, body);
    if (method === 'POST' && route === 'spreads') return saveSpreads(ix, body);
    const what = REFUSED[route] ?? (route.startsWith('scholar/') ? 'The Scholar Archive' : 'This function');
    return { status: 409, body: { error: notice(what), portable: true } };
  }

  // What Card HTML may hold: the tags the renderer writes. A chart's page lives in its own frame,
  // so no script, style, form or foreign content has a place here.
  const TAGS = new Set(['a', 'b', 'blockquote', 'br', 'code', 'dd', 'del', 'div', 'dl', 'dt', 'em', 'figure', 'h1',
    'h2', 'h3', 'h4', 'h5', 'h6', 'hr', 'i', 'iframe', 'img', 'input', 'ins', 'kbd', 'li', 'mark', 'ol', 'p', 'pre',
    's', 'small', 'span', 'strong', 'sub', 'sup', 'table', 'tbody', 'td', 'tfoot', 'th', 'thead', 'tr', 'u', 'ul']);
  const ATTRIBUTES = new Set(['class', 'title', 'data-artifact', 'data-chart', 'data-target', 'data-meaning', 'data-reason']);

  const keepTag = (tag) => TAGS.has(tag.toLowerCase());

  /** Whether one attribute of Card HTML stays. Nothing here can carry a script or an address out. */
  function keepAttr(tag, name, value) {
    if (name === 'href') return tag === 'a' && /^#\/(card|place|conn)\//.test(value);
    if (name === 'alt' || name === 'loading') return tag === 'img' || (name === 'loading' && tag === 'iframe');
    if (name === 'style') return /^text-align:\s*(left|right|center)$/.test(value);
    if (name === 'start') return tag === 'ol';
    if (name === 'type') return tag === 'input' && value === 'checkbox';
    if (name === 'disabled' || name === 'checked') return tag === 'input';
    return ATTRIBUTES.has(name);
  }

  /** Read a Term link's meaning and recover an authored handle from a legacy hint. */
  function linkFacts(href, title) {
    const prefix = '#/card/';
    if (!href || !href.startsWith(prefix)) return null;
    let target;
    try {
      target = decodeURIComponent(href.slice(prefix.length));
    } catch {
      return null;
    }
    const suffix = ` · ${target}`;
    if (title && title.endsWith(suffix)) return { target, meaning: title.slice(0, -suffix.length) };
    const sep = title ? title.lastIndexOf(' · ') : -1;
    if (sep >= 0) return { target: title.slice(sep + 3) || target, meaning: title.slice(0, sep) };
    const handle = (title ?? '').trim();
    return { target: /^(?:~[1-9]\d*(?:#[1-9]\d*)?)$/.test(handle) ? handle : target, meaning: '' };
  }

  /** The `data:` address of a stored figure, or `null` for anything that is not plainly an image. */
  function figureSource(artifact) {
    if (!artifact || !/^image\/(png|jpeg|gif|webp|svg\+xml)$/.test(artifact.type)) return null;
    if (!/^[A-Za-z0-9+/]+=*$/.test(artifact.base64 || '')) return null;
    return `data:${artifact.type};base64,${artifact.base64}`;
  }

  /**
   * A stored chart page as it opens: its theme and its scripts filled in, as `serve_chart_page`
   * does on the service. A chart page in the export names these only as placeholders, so seventy
   * charts carry no seventy copies of KaTeX and its fonts.
   */
  function chartDocument(page, theme, parts) {
    const fill = (text, mark, value) => {
      const at = text.indexOf(mark);
      return at < 0 ? text : text.slice(0, at) + value + text.slice(at + mark.length);
    };
    // This file is inlined into the page, so its text must not read as a tag that ends its script.
    const themed = fill(page, '__ZT_THEME__', theme);
    // A frame paints its own canvas in the dark theme, so it takes the card's paper.
    const paper = '<style>html { background: var(--zt-paper) !important; }</style>';
    const framed = fill(themed, '<\!--zt:frame-->', `<script>${parts.frame}<\/script>${paper}`);
    return fill(framed, '<\!--zt:katex-->', `<style>${parts.katexCss}</style>\n<script>${parts.katexJs}<\/script>`);
  }

  return {
    refusal, open, respond, restoreSpreads, notice, elsewhere, bodyOf, visibleText, keepTag, keepAttr, linkFacts, figureSource, chartDocument,
  };
});
