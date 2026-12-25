//! #238: the GUI stays responsive with very large successor lists. The Map's focus lens shows a
//! window of a long sibling list and folds the rest into bundles; the page's pure rules run here
//! under Node, as the other `src/gui/*.js` modules do.

use super::*;

/// Run `expression` under Node with `src/gui/layout.js` bound to `L`, and answer the JSON it
/// prints; `None` when Node is not installed (the test then says so and passes).
pub(super) fn layout_js(expression: &str) -> Option<Value> {
    run_page_js("layout.js", LAYOUT_JS, "L", TREE_HELPERS, expression)
}

fn run_page_js(
    module: &str,
    source: &str,
    binding: &str,
    setup: &str,
    expression: &str,
) -> Option<Value> {
    let dir = tempfile::tempdir().expect("temp dir");
    let file = dir.path().join(module);
    fs::write(&file, source).expect("page module");
    let driver = dir.path().join("driver.mjs");
    let script = format!(
        "import {{ createRequire }} from 'node:module';\n\
         const require = createRequire(import.meta.url);\n\
         const {binding} = require(process.argv[2]);\n\
         {setup}\n\
         process.stdout.write(JSON.stringify(({expression})));\n"
    );
    fs::write(&driver, script).expect("driver");
    let output = match std::process::Command::new("node")
        .arg(&driver)
        .arg(&file)
        .output()
    {
        Ok(output) => output,
        Err(_) => return None,
    };
    assert!(
        output.status.success(),
        "node failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout).expect("UTF-8 output");
    Some(serde_json::from_str(&text).unwrap_or_else(|error| panic!("driver printed {text:?}: {error}")))
}

fn check_frontend(expression: &str) {
    let sources = json!({"app": APP_JS, "css": APP_CSS, "layout": LAYOUT_JS, "features": FEATURES_JS,
        "chart": CHART_JS, "connections": CONNECTIONS_JS, "portableRules": PORTABLE_RULES_JS,
        "lensBenchmark": concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/gui-bench/lens-bench.mjs")});
    let Some(checks) = run_page_js(
        "frontend.cjs",
        &format!("module.exports = {sources};"),
        "sources",
        r#"
const vm = require('node:vm');
const assert = require('node:assert/strict');
function loadApp(bindings, { window: windowGlobals, ...globals }, setup = '', app = sources.app) {
  const placeholder = { content: 'test', getAttribute() {}, addEventListener() {} };
  const context = vm.createContext({
    window: {
      ZtConnections: vm.runInNewContext(sources.connections + '\nZtConnections;', { TextEncoder }),
      ResizeObserver: globals.ResizeObserver,
      addEventListener() {},
      ...windowGlobals,
    },
    document: { querySelector: () => placeholder, addEventListener() {} },
    ...globals,
  });
  vm.runInContext(sources.layout, context, { filename: 'layout.js' });
  vm.runInContext(sources.features, context, { filename: 'features.js' });
  // Load the app's real functions without starting the service polling or installing the GUI.
  const boot = '(PORTABLE ? PORTABLE.ready : Promise.resolve()).then(boot);';
  assert.ok(app.includes(boot), 'app.js boot call');
  vm.runInContext(app.replace(boot, `${setup}\nObject.assign(globalThis, { ${bindings} });`), context,
    { filename: 'app.js' });
  return context;
}

function mapPage({ width = 1400, height = 1000, bindings = '', setup = '', globals: overrides = {}, observeSky = false } = {}) {
  const layoutReads = [];
  const queries = [];
  const synced = [];
  const added = [];
  class Element {
    constructor(tag) {
      this.tag = tag;
      this.className = '';
      this.title = '';
      this.value = '';
      this.hidden = false;
      this.children = [];
      this.dataset = {};
      this.events = new Map();
      this.attrs = new Map();
      this.style = { setProperty(key, value) { this[key] = value; }, removeProperty(key) { delete this[key]; } };
      const classes = () => new Set(this.className.split(/\s+/).filter(Boolean));
      this.classList = {
        contains: (name) => classes().has(name),
        toggle: (name, on = !classes().has(name)) => {
          const names = classes();
          if (on) names.add(name); else names.delete(name);
          this.className = [...names].join(' ');
        },
        add: (...names) => names.forEach((name) => this.classList.toggle(name, true)),
        remove: (...names) => names.forEach((name) => this.classList.toggle(name, false)),
      };
    }
    setAttribute(key, value) {
      this.attrs.set(key, String(value));
      if (key === 'class') this.className = String(value);
      if (key === 'value') this.value = String(value);
      if (key.startsWith('data-')) this.dataset[dataKey(key)] = String(value);
    }
    getAttribute(key) { return this.attrs.get(key) ?? null; }
    hasAttribute(key) { return this.attrs.has(key); }
    removeAttribute(key) { this.attrs.delete(key); }
    addEventListener(type, callback) { this.events.set(type, callback); }
    removeEventListener(type) { this.events.delete(type); }
    emit(type) { return this.events.get(type)?.({ currentTarget: this, target: this, stopPropagation() {}, preventDefault() {} }); }
    focus() { globals.document.activeElement = this; }
    contains(node) { return node === this || this.children.some((child) => child instanceof Element && child.contains(node)); }
    get childNodes() { return this.children; }
    get parentElement() { return this.parent ?? null; }
    get isConnected() { return this.parent ? this.parent.isConnected : elements.get(this.selector) === this; }
    append(...nodes) {
      for (const node of nodes) {
        if (node instanceof Element) { node.remove(); node.parent = this; }
        this.children.push(node);
        if (this === elements.get('#nodes')) added.push(node);
      }
    }
    prepend(...nodes) {
      this.append(...nodes);
      this.children.unshift(...this.children.splice(this.children.length - nodes.length));
    }
    before(...nodes) {
      const parent = this.parent;
      if (!parent) return;
      for (const node of nodes) {
        if (node instanceof Element) { node.remove(); node.parent = parent; }
        parent.children.splice(parent.children.indexOf(this), 0, node);
      }
    }
    replaceWith(...nodes) { this.before(...nodes); this.remove(); }
    remove() {
      if (this.parent) this.parent.children.splice(this.parent.children.indexOf(this), 1);
      this.parent = null;
    }
    replaceChildren(...nodes) {
      for (const child of this.children) if (child instanceof Element) child.parent = null;
      this.children = [];
      this.append(...nodes);
    }
    cloneNode(deep) {
      const clone = new Element(this.tag);
      for (const [key, value] of this.attrs) clone.setAttribute(key, value);
      clone.className = this.className;
      clone.textContent = this.textContent;
      if (deep) clone.append(...this.children.map((child) => child instanceof Element ? child.cloneNode(true) : child));
      return clone;
    }
    get firstChild() { return this.children[0]; }
    get options() { return this.children.filter((child) => child.tag === 'option'); }
    matches(selector) {
      return selector.split(/,\s*/).some((part) => {
        const attrs = [...part.matchAll(/\[([\w-]+)(?:="([^"]*)")?\]/g)];
        const base = part.replace(/\[[^\]]*\]/g, '');
        const [tag, ...classes] = base.split('.');
        return (!tag || tag === this.tag) && classes.every((name) => this.classList.contains(name))
          && attrs.every(([, key, value]) => {
            const found = key.startsWith('data-') ? this.dataset[dataKey(key)] : this.getAttribute(key);
            return found != null && (value === undefined || found === value);
          });
      });
    }
    querySelectorAll(selector) {
      if (selector.startsWith(':scope > :is(')) {
        const row = this.children.find((child) => child instanceof Element && child.matches('.top, .card-meta, .pullout-head, .sd-head, .addrs, .stamps'));
        if (!row) return [];
        return row.matches('.addrs, .stamps') ? [row] : row.querySelectorAll(':scope > .addrs, .stamps');
      }
      const direct = selector.startsWith(':scope > ');
      const part = direct ? selector.slice(9) : selector;
      const children = this.children.filter((child) => child instanceof Element);
      if (direct) return children.filter((child) => child.matches(part));
      return children.flatMap((child) => [
        ...(child.matches(part) ? [child] : []), ...child.querySelectorAll(part),
      ]);
    }
    querySelector(selector) { return this.querySelectorAll(selector)[0] ?? null; }
    get clientWidth() { return this.w ?? 400; }
    get clientHeight() { return this.readHeight('clientHeight'); }
    get offsetHeight() { return this.readHeight('offsetHeight'); }
    get offsetWidth() { return this.clientWidth; }
    get offsetLeft() { return this.left ?? 0; }
    get scrollWidth() { return this.clientWidth; }
    getBoundingClientRect() { return { width: this.clientWidth, height: this.readHeight('getBoundingClientRect') }; }
    readHeight(method) {
      if (this.selector === '.stage-bar' || this.selector === '#subtree-switcher') layoutReads.push([this.selector, method]);
      return this.hidden ? 0 : this.height ?? 0;
    }
  }
  const dataKey = (key) => key.slice(5).replace(/-([a-z])/g, (_, letter) => letter.toUpperCase());
  const elements = new Map();
  const element = (selector) => {
    if (!elements.has(selector)) elements.set(selector, Object.assign(new Element('div'), { selector, content: 'test' }));
    return elements.get(selector);
  };
  Object.assign(element('#viewport'), { w: width, height });
  for (const selector of ['#lens-toggle', '#term-toggle', '#cross-toggle']) element(selector).append(new Element('span'));
  const query = (selector) => {
    queries.push(selector);
    const [root, ...rest] = selector.split(' ');
    if (elements.has(root)) return rest.length ? element(root).querySelectorAll(rest.join(' ')) : [element(root)];
    return [...elements.values()].flatMap((node) => node.querySelectorAll(selector));
  };
  const observers = [];
  class ResizeObserver {
    constructor(callback) { this.callback = callback; this.targets = new Set(); observers.push(this); }
    observe(target) { this.targets.add(target); }
    unobserve(target) { this.targets.delete(target); }
    disconnect() { this.targets.clear(); }
  }
  let now = 0;
  let next = 0;
  let frameRequests = 0;
  const frames = new Map();
  const timers = new Map();
  const advance = (ms) => {
    const through = now + ms;
    for (;;) {
      const nextTimer = [...timers].filter(([, timer]) => timer.at <= through).sort((a, b) => a[1].at - b[1].at)[0];
      if (!nextTimer) break;
      const [id, timer] = nextTimer;
      timers.delete(id); now = timer.at; timer.run();
    }
    now = through;
  };
  const globals = {
    Node: Element, TextEncoder, ResizeObserver, location: { hash: '' }, CSS: { escape: String },
    ZtLock: { activeLock: () => null }, matchMedia: () => ({ matches: false }),
    document: {
      documentElement: { dataset: {} },
      querySelector: (selector) => query(selector)[0] ?? (/^#[\w-]+$|^\.stage-bar$|^\.zoom$|^meta\[/.test(selector) ? element(selector) : null),
      querySelectorAll: query,
      createElement: (tag) => new Element(tag), createElementNS: (_ns, tag) => new Element(tag),
      addEventListener() {},
    },
    requestAnimationFrame(run) { frameRequests++; frames.set(++next, run); return next; },
    cancelAnimationFrame(id) { frames.delete(id); },
    setTimeout(run, delay = 0) { timers.set(++next, { run, at: now + delay }); return next; },
    clearTimeout(id) { timers.delete(id); }, setInterval() {},
    performance: { now: () => now }, fetch: () => new Promise(() => {}),
    recordSync(want) { synced.push(new Set(want)); },
    ...overrides,
  };

  // Observe the Map's closed-over state and sync calls without replacing its behavior.
  const mapStart = sources.app.indexOf('  const map = (() => {');
  const end = sources.app.indexOf('\n    return {\n      render,', mapStart);
  assert.ok(mapStart >= 0 && end > mapStart, 'Map closure');
  let app = sources.app.slice(0, end) + `
    const syncForTest = sync;
    sync = (want, ...args) => { recordSync(want); return syncForTest(want, ...args); };
    globalThis.mapProbe = {
      snapshot: () => ({ view, drawn, hovered, gliding }), els, cull, content, structural,
      edges: () => edgePlan,
      stageTop: () => stageTop(), cameraTarget, inView,
    };
  ` + sources.app.slice(end);
  if (observeSky) {
    const skyStart = app.indexOf('  const sky = (() => {');
    const skyEnd = app.indexOf('\n    return self;', skyStart);
    assert.ok(skyStart >= 0 && skyEnd > skyStart, 'Constellation closure');
    app = app.slice(0, skyEnd) + `
    const pickForTest = pick;
    let picks = 0;
    pick = (event) => { picks++; return pickForTest(event); };
    globalThis.skyProbe = { pick, picks: () => picks, layout: () => layout, loading: () => loading };
    ` + app.slice(skyEnd);
  }
  const page = loadApp('state, map, camera, applyCamera, boot, setMode, renderStage, renderCrossingSource, '
    + 'showPending, pointerLoads, markSpan, paintSpan, spanState: () => spanMark, CONN' + bindings, globals, `
    installTheme = installSteadyHand = installPanZoom = installCommandBar = installKeys = () => {};
    nav.install = () => {};
    hydrateSpreads = renderAskBar = renderTableCount = () => {};
    tableView.render = () => 0;
    ${observeSky ? '' : 'sky.show = () => {};'}
    ${setup}
  `, app);
  return {
    page, element, layoutReads, queries, synced, added, frames, advance, frameRequests: () => frameRequests,
    nextFrame(ms = 500) {
      advance(ms);
      const batch = [...frames.values()]; frames.clear();
      for (const run of batch) run(now);
    },
    resize() {
      for (const observer of observers) observer.callback([...observer.targets].map((target) => {
        const width = target.w ?? 400;
        const height = target.hidden ? 0 : target.height ?? 0;
        const box = [{ inlineSize: width, blockSize: height }];
        return { target, contentRect: { width, height }, borderBoxSize: box, contentBoxSize: box };
      }), observer);
    },
  };
}

function mapCoordinate(coord_id, coord, parent_coord_id, edge, fields = {}) {
  return { coord_id, coord, parent_coord_id, edge, home_address: coord, card_id: coord_id,
    title: coord, status: 'live', is_filing: true, ...fields };
}

function mapTree(page, coordinates, fields = {}, connections = null) {
  const { state, ZtLayout: L } = page;
  const tree = { tree: 'B', tree_id: 'tid-b', root: coordinates[0].coord, role: 'literature', kind: 'literature',
    title: 'Book B', archive_revision: 7, ...fields };
  const cards = coordinates.map((row) => ({ address: row.home_address, title: row.title, links: [], kinds: {} }));
  const byAddress = new Map(cards.map((card) => [card.address, card]));
  const outline = L.coordinateOutline(coordinates, connections === null ? byAddress : null, connections);
  Object.assign(tree, { coordinates, cards, connections: connections || [], byCoord: outline.byCoord, byHome: outline.byHome });
  Object.assign(state, {
    tree, outline, byCoordId: outline.byCoordId, coordinatesByCard: outline.coordinatesByCard,
    revision: tree.archive_revision, activeCoordId: null, conn: null, mode: 'map', expandAll: false,
    overview: { trees: [tree], stats: { total: cards.length }, revision: tree.archive_revision },
    prepared: { treeId: tree.tree, generation: 0, outline, byAddress, rawTree: tree, preparedTree: tree, byCoordId: outline.byCoordId,
      byHome: outline.byHome, coordinatesByCard: outline.coordinatesByCard, archive_revision: tree.archive_revision },
  });
  return tree;
}

function mapFocus(state, id) {
  const row = state.byCoordId.get(id);
  state.card = { address: row.home_address, tree: state.tree.tree, archive_revision: state.revision,
    outbound: [], inbound: [] };
  state.activeCoordId = id;
}

function mapBookRows(book = 'B') {
  return [
    mapCoordinate('r0', book, null, 'root'),
    mapCoordinate('c1', `${book}/1`, 'r0', 'direct'),
    mapCoordinate('c2', `${book}/2`, 'c1', 'direct'),
    mapCoordinate('c3', `${book}/1|a`, 'c1', 'side', {
      home_address: `${book}/1`, card_id: 'c1', is_filing: false, slot: 1,
    }),
  ];
}

function attachMapSubtree(state) {
  const trees = [{ tree: 'B~1', tree_id: 'tid-s1', title: 'First subtree', subtree_num: 1,
    attached_tree_id: 'tid-b', attached_to: 'B', workspace: 'human' }];
  state.connListing = { archiveId: state.archiveId, resetGen: state.resetGen, connectionListWrites: 1, trees };
  state.connectionTreesById.set(trees[0].tree_id, trees[0]);
  state.subtreesByParentId.set('tid-b', trees);
  state.subtreeCountsByParentId.set('tid-b', 1);
}

function deferredResponse() {
  let resolve, reject;
  const promise = new Promise((yes, no) => { resolve = yes; reject = no; });
  return { promise, resolve, reject };
}

function frontendResponse(data, status = 200) {
  return { ok: status === 200, status, json: async () => structuredClone(data) };
}

function integrationPage(answer, { portable = false, cabinet = false, bindings = '', setup = '', globals = {} } = {}) {
  const requests = [], arrivals = [];
  const location = { hash: '' };
  const dom = mapPage({
    bindings: ', api, readTree, cachedTree, readCardWithPlaces, cardAt, askPlaces, placesCache, route, refresh, '
      + 'preparedTrees, cardCache, spanMark, missingNodes, takeOverview, treePrints' + bindings,
    globals: {
      AbortController, location,
      ZtLock: { activeLock: () => null, refusalText: () => null },
      window: portable ? { ZtPortable: {} } : {},
      history: { state: null, replaceState(state, _title, hash) { this.state = state; if (hash) location.hash = hash; } },
      recordArrival: (target) => arrivals.push(target),
      async fetch(path, options) {
        const { pathname, searchParams: query } = new URL(path, 'http://test');
        const request = { path, endpoint: pathname.slice('/api/'.length), query,
          body: options.body ? JSON.parse(options.body) : null };
        requests.push(request);
        return answer(request);
      },
      ...globals,
    },
    setup: `
      nav.arrive = recordArrival;
      nav.remember = renderTopbar = paintReader = paintLocks = () => {};
      map.markPending = () => {};
      renderStage = () => {};
      ${cabinet ? '' : 'renderRail = () => {};'}
      ${setup}
    `,
  });
  return {
    ...dom, requests, arrivals, location,
    go(hash) { location.hash = hash; return dom.page.route(); },
    catalog(overview) { dom.page.takeOverview(overview, dom.page.treePrints(overview)); },
  };
}

function integrationOverview(revision, ...trees) {
  return { revision, fingerprint: 'overview-' + revision, trees };
}

function integrationTree(tree, revision, coordinates = [], fields = {}) {
  const role = tree === '0' ? 'topic' : tree.includes('~') ? 'connection' : 'literature';
  const root = role === 'topic' ? '0/0' : tree;
  const cards = coordinates.filter((row) => row.is_filing).map((row) => ({
    address: row.home_address, card_id: row.card_id, parent: coordinates.find((p) => p.coord_id === row.parent_coord_id)?.home_address,
    edge: row.edge, title: row.title, links: [], kinds: {},
  }));
  return { tree, tree_id: 'tid-' + tree, root, role, kind: role, title: 'Tree ' + tree, count: cards.length,
    workspace: 'human', archive_revision: revision, fingerprint: 'filing-' + tree,
    coordinates, cards, ...fields };
}

function integrationCard(address, tree, revision, fields = {}) {
  return { address, tree, home_tree_key: tree, home_tree_id: 'tid-' + tree,
    card_id: address, archive_revision: revision, workspace: 'human', title: address,
    places: [], outbound: [], inbound: [], ...fields };
}

function connectionStation(id, coord, parent, edge, fields = {}) {
  return mapCoordinate(id, coord, parent, edge, {
    tree: 'B~1', tree_id: 'tid-B~1', tree_role: 'connection', host: 'B~1', host_workspace: 'human',
    ...fields,
  });
}

function asLegacyConnection(tree) {
  return { ...tree, root: tree.tree + '/0', placements: tree.coordinates };
}

function m6ConnectionTree(key, parent = null, subtreeNum = null, workspace = 'human', extraStations = []) {
  const rootId = 'root-' + key;
  const root = connectionStation(rootId, key + '/0', null, 'root', {
    home_address: key, card_id: rootId, origin: 'native',
    tree: key, tree_id: 'tid-' + key, host: key, host_workspace: workspace,
  });
  return integrationTree(key, 1, [root, ...extraStations], {
    root_coord_id: rootId, tree_rev: 1, workspace, attached_tree_id: parent?.tree_id,
    attached_to: parent?.tree, subtree_num: subtreeNum, mounted: extraStations.length, native: 0, connections: [],
  });
}

function m6Place(tree, row) {
  return { ...row, tree: tree.tree, tree_id: tree.tree_id, tree_role: tree.role,
    host_workspace: tree.workspace, host_tree_rev: tree.tree_rev };
}

function constellationFixture(extraCards = 0) {
  const trees = [
    { tree: 'Book~1', root: 'Book~1', workspace: 'agent', kind: 'connection', title: 'Connections', count: 3 },
    { tree: '1', root: '1/0', workspace: 'human', kind: 'topic', title: 'Topic', count: 2 },
    { tree: 'Book', root: 'Book', workspace: 'agent', kind: 'literature', title: 'Book title', count: 2 + extraCards },
  ];
  const nodes = [
    [0, 'Book~1', -1, 'root', 0, 'Connection root', [], []],
    [1, '1/0', -1, 'root', 0, 'Topic root', [], []],
    [2, 'Book', -1, 'root', 0, 'Book root', [], []],
    [0, 'Book~1#1', 0, 'direct', 2, 'First connection', [1, 4], [1, 2]],
    [2, 'Book/1', 2, 'direct', 12, 'Chapter', [], []],
    [0, 'Book~1#2', 3, 'side', 0, 'Second connection', [2], [4]],
    [1, '1/1', 1, 'direct', 0, 'Topic card', [], []],
  ];
  let parent = 4;
  for (let i = 0; i < extraCards; i++) {
    const idx = nodes.length;
    nodes.push([2, 'Book/' + (i + 2), parent, 'direct', 0, 'Chapter ' + (i + 2), [], []]);
    parent = idx;
  }
  return { trees, nodes };
}

function legacyConstellation({ trees, nodes }) {
  return nodes.map(([treeIdx, address, parent, edge, inbound, title, ordinary, terms]) => {
    const at = (idx) => nodes[idx][1];
    return { tree: trees[treeIdx].tree, kind: trees[treeIdx].kind, address, parent: nodes[parent]?.[1] ?? null,
      edge, inbound, title, links: [...new Set([...ordinary, ...terms])].map(at),
      term_use_targets: terms.map(at), ordinary_and_term: ordinary.filter((idx) => terms.includes(idx)).map(at) };
  });
}

function constellationPage(data, { portable = false } = {}) {
  const requests = [];
  const dom = mapPage({ observeSky: true, bindings: ', sky, api, takeOverview, treePrints',
    setup: 'paintLocks = applyFeatures = () => {};',
    globals: {
      window: portable ? { ZtPortable: {} } : {},
      getComputedStyle: () => ({ getPropertyValue: (name) => name }),
      async fetch(path) { requests.push(path); return { ok: true, json: async () => data }; },
    },
  });
  const { page, element } = dom;
  page.state.mode = 'constellation';
  const canvas = element('#sky');
  const label = element('#sky-label');
  label.hidden = true;
  Object.assign(canvas, { w: 800, height: 600, getBoundingClientRect: () => ({ left: 7, top: 11, width: 800, height: 600 }) });
  const loading = page.document.createElement('span');
  loading.className = 'vl-text';
  element('#sky-loading').append(loading);
  let path = [], dash = [];
  const paints = { fills: [], strokes: [], draws: 0 };
  const ctx = {
    setTransform() {}, clearRect() { paints.draws++; paints.fills.length = paints.strokes.length = 0; },
    beginPath() { path = []; },
    moveTo(...args) { path.push(['move', ...args]); },
    lineTo(...args) { path.push(['line', ...args]); },
    quadraticCurveTo(...args) { path.push(['curve', ...args]); },
    arc(x, y, r) {
      assert.ok([x, y, r].every(Number.isFinite), 'finite Canvas coordinates and radius');
      path.push(['arc', x, y, r]);
    },
    fill() { paints.fills.push({ path, color: this.fillStyle, alpha: this.globalAlpha }); },
    stroke() { paints.strokes.push({ path, dash, color: this.strokeStyle }); },
    setLineDash(value) { dash = Array.from(value); },
    measureText: (text) => ({ width: text.length * 6 }),
    fillText() {},
  };
  canvas.getContext = () => ctx;
  const { sky, skyProbe } = page;
  const cam = page.camera.constellation;
  return { ...dom, sky, skyProbe, cam, label, canvas, paints, requests,
    event(x, y) { return { clientX: 407 + cam.x + x * cam.k, clientY: 311 + cam.y + y * cam.k }; },
    async open() {
      sky.show();
      await skyProbe.loading();
      return skyProbe.layout();
    },
  };
}
"#,
        &format!(
            "Object.fromEntries(Object.entries(({expression})).map(([name, result]) => [name, result ?? null]))"
        ),
    ) else {
        eprintln!("node is not installed; the frontend checks were not run");
        return;
    };
    assert_checks(&checks);
}

fn assert_checks(checks: &Value) {
    let checks = checks.as_object().expect("named frontend checks");
    assert!(!checks.is_empty(), "frontend returned no named checks");
    let failed: Vec<_> = checks
        .iter()
        .filter_map(|(name, passed)| {
            (passed.as_bool() != Some(true)).then(|| format!("{name} (expected true, got {passed})"))
        })
        .collect();
    assert!(failed.is_empty(), "frontend checks failed:\n{}", failed.join("\n"));
}

/// Trees for the lens tests. `label(n)` is the n-th Side label (1 = a, 27 = aa), as the archive
/// orders them. `sideList(n)` is the Literature tree `B`: root `B`, its Direct successor `B/1`, and
/// `n` Side successors `B/1|a`, `B/1|b`, ... under `B/1`. `mainLine(n)` is the Topic tree `7/0`
/// with a Direct run `7/1` ... `7/n`.
const TREE_HELPERS: &str = r#"
const label = (n) => { let s = ''; while (n > 0) { n -= 1; s = String.fromCharCode(97 + (n % 26)) + s; n = Math.floor(n / 26); } return s; };
const card = (address, parent, edge) => ({ address, parent, edge, links: [], kinds: {} });
const sideList = (n) => {
  const cards = [card('B', null, 'root'), card('B/1', 'B', 'direct')];
  for (let i = 1; i <= n; i += 1) cards.push(card('B/1|' + label(i), 'B/1', 'side'));
  return L.outline(cards, 'B');
};
const mainLine = (n) => {
  const cards = [card('7/0', null, 'root')];
  for (let i = 1; i <= n; i += 1) cards.push(card('7/' + i, i === 1 ? '7/0' : '7/' + (i - 1), 'direct'));
  return L.outline(cards, '7/0');
};
const shape = (view, parent) => {
  const rows = view.nodes.filter((n) => n.kind === 'bundle' ? n.parent === parent : view.index.get(n.address) && n.up === parent);
  return rows.map((n) => (n.kind === 'bundle' ? { bundle: n.count, from: n.from, through: n.through } : n.address));
};
"#;

/// A Card on the path in a list of 1,600 Side successors sees its own slip, eight siblings on each
/// side, the list's first and last slip, and two bundles that hold every other slip of the list.
#[test]
fn a_long_list_on_the_path_shows_a_window_and_two_bundles() {
    let Some(out) = layout_js(
        "(() => {
           const tree = sideList(1600);
           const focus = 'B/1|' + label(800);
           const view = L.focusLens(tree, focus, {});
           return { rows: shape(view, 'B/1'), total: view.nodes.length };
         })()",
    ) else {
        eprintln!("node is not installed; the layout module was not run");
        return;
    };
    let rows = out["rows"].as_array().expect("rows");
    let mut expected = vec![json!("B/1|a"), json!({ "bundle": 790, "from": "B/1|b", "through": "B/1|adk" })];
    for n in 792..=808 {
        expected.push(json!(format!("B/1|{}", label(n))));
    }
    expected.push(json!({ "bundle": 791, "from": format!("B/1|{}", label(809)), "through": format!("B/1|{}", label(1599)) }));
    expected.push(json!(format!("B/1|{}", label(1600))));
    assert_eq!(rows, &expected, "{out}");
    // The root, B/1, 19 slips and 2 bundles.
    assert_eq!(out["total"], 23);
}

/// The focus's own long list starts at its first slip: seventeen slips, one bundle, the last slip.
/// A riffle of that bundle (its `anchor` as the window) shows the slips just behind it, and the
/// Pointer stays where it is.
#[test]
fn the_focus_list_starts_at_its_first_slip_and_a_riffle_moves_the_window() {
    let Some(out) = layout_js(
        "(() => {
           const tree = sideList(1600);
           const view = L.focusLens(tree, 'B/1', {});
           const bundle = view.nodes.find((n) => n.kind === 'bundle');
           const riffled = L.focusLens(tree, 'B/1', { windows: { 'B/1': bundle.anchor } });
           return { rows: shape(view, 'B/1'), anchor: bundle.anchor, riffled: shape(riffled, 'B/1'), focus: riffled.focus };
         })()",
    ) else {
        eprintln!("node is not installed; the layout module was not run");
        return;
    };
    let mut expected: Vec<Value> = (1..=17).map(|n| json!(format!("B/1|{}", label(n)))).collect();
    expected.push(json!({ "bundle": 1582, "from": format!("B/1|{}", label(18)), "through": format!("B/1|{}", label(1599)) }));
    expected.push(json!(format!("B/1|{}", label(1600))));
    assert_eq!(out["rows"].as_array().unwrap(), &expected, "{out}");
    // The bundle starts at index 17; the riffled window starts there.
    assert_eq!(out["anchor"], 17 + 8);
    let riffled = out["riffled"].as_array().unwrap();
    assert_eq!(riffled[0], json!("B/1|a"));
    assert_eq!(riffled[1], json!({ "bundle": 16, "from": "B/1|b", "through": format!("B/1|{}", label(17)) }));
    assert_eq!(riffled[2], json!(format!("B/1|{}", label(18))), "the window starts at the first slip the bundle held");
    assert_eq!(riffled[18], json!(format!("B/1|{}", label(34))));
    assert_eq!(out["focus"], "B/1", "a riffle never moves the Pointer");
}

/// A list of thirty shows whole, as every list did before; the thirty-first slip opens a window.
#[test]
fn thirty_slips_show_whole_and_thirty_one_open_a_window() {
    let Some(out) = layout_js(
        "(() => ({
           thirty: shape(L.focusLens(sideList(30), 'B/1|a', {}), 'B/1'),
           more: shape(L.focusLens(sideList(31), 'B/1|a', {}), 'B/1'),
         }))()",
    ) else {
        eprintln!("node is not installed; the layout module was not run");
        return;
    };
    let thirty: Vec<Value> = (1..=30).map(|n| json!(format!("B/1|{}", label(n)))).collect();
    assert_eq!(out["thirty"].as_array().unwrap(), &thirty);
    let mut more: Vec<Value> = (1..=17).map(|n| json!(format!("B/1|{}", label(n)))).collect();
    more.push(json!({ "bundle": 13, "from": format!("B/1|{}", label(18)), "through": format!("B/1|{}", label(30)) }));
    more.push(json!(format!("B/1|{}", label(31))));
    assert_eq!(out["more"].as_array().unwrap(), &more);
}

/// A long main line (the root's Direct run) is windowed in the root's column: the bundle hangs
/// below the Card before it, and the Card after a bundle hangs below the bundle, so the column
/// reads as one unbroken run.
#[test]
fn a_long_main_line_hangs_its_bundles_in_the_run() {
    let Some(out) = layout_js(
        "(() => {
           const view = L.focusLens(mainLine(200), '7/100', {});
           const at = (a) => view.index.get(a);
           const bundles = view.nodes.filter((n) => n.kind === 'bundle');
           return {
             rows: shape(view, '7/0'),
             edges: view.edges.filter((e) => e.from.startsWith('bundle') || e.to.startsWith('bundle')).map((e) => [e.from, e.to, e.shape]),
             column: [...new Set(view.nodes.map((n) => n.x))],
             ordered: view.nodes.every((n, i, all) => i === 0 || n.y >= all[i - 1].y),
           };
         })()",
    ) else {
        eprintln!("node is not installed; the layout module was not run");
        return;
    };
    let mut rows = vec![json!("7/1"), json!({ "bundle": 90, "from": "7/2", "through": "7/91" })];
    rows.extend((92..=108).map(|n| json!(format!("7/{n}"))));
    rows.push(json!({ "bundle": 91, "from": "7/109", "through": "7/199" }));
    rows.push(json!("7/200"));
    assert_eq!(out["rows"].as_array().unwrap(), &rows, "{out}");
    assert_eq!(
        out["edges"],
        json!([
            ["7/1", "bundle:7/0:1", "down"],
            ["bundle:7/0:1", "7/92", "down"],
            ["7/108", "bundle:7/0:108", "down"],
            ["bundle:7/0:108", "7/200", "down"],
        ])
    );
    assert_eq!(out["column"], json!([0]), "one column");
    assert_eq!(out["ordered"], true, "rows never overlap upward");
}

/// Whole tree unfolds every branch but keeps the window: a long list stays a window and its
/// bundles, and a slip folded in a bundle brings none of its own successors.
#[test]
fn whole_tree_keeps_the_window() {
    let Some(out) = layout_js(
        "(() => {
           const cards = [card('B', null, 'root'), card('B/1', 'B', 'direct')];
           for (let i = 1; i <= 100; i += 1) cards.push(card('B/1|' + label(i), 'B/1', 'side'));
           cards.push(card('B/1|bv|a', 'B/1|bv', 'side'));
           cards.push(card('B/1|b|a', 'B/1|b', 'side'));
           const view = L.focusLens(L.outline(cards, 'B'), 'B', { expandAll: true });
           return {
             count: view.nodes.filter((n) => n.kind !== 'bundle').length,
             bundles: view.nodes.filter((n) => n.kind === 'bundle').map((n) => [n.count, n.cards]),
             shownDeep: view.index.has('B/1|b|a'), hiddenDeep: view.index.has('B/1|bv|a'),
           };
         })()",
    ) else {
        eprintln!("node is not installed; the layout module was not run");
        return;
    };
    // B, B/1, 17 slips + the last, and B/1|b|a under a shown slip.
    assert_eq!(out["count"], 21, "{out}");
    // 82 slips folded, one of them (B/1|bv) carrying its own Side successor.
    assert_eq!(out["bundles"], json!([[82, 83]]));
    assert_eq!(out["shownDeep"], true);
    assert_eq!(out["hiddenDeep"], false);
}

/// A Card the focus links to stands up even inside a bundle, and splits it in two.
#[test]
fn a_linked_slip_splits_its_bundle() {
    let Some(out) = layout_js(
        "(() => {
           const tree = sideList(100);
           const target = 'B/1|' + label(60);
           const view = L.focusLens(tree, 'B/1|a', { links: [target] });
           return { rows: shape(view, 'B/1'), role: view.index.get(target).role };
         })()",
    ) else {
        eprintln!("node is not installed; the layout module was not run");
        return;
    };
    let mut rows: Vec<Value> = (1..=17).map(|n| json!(format!("B/1|{}", label(n)))).collect();
    rows.push(json!({ "bundle": 42, "from": format!("B/1|{}", label(18)), "through": format!("B/1|{}", label(59)) }));
    rows.push(json!(format!("B/1|{}", label(60))));
    rows.push(json!({ "bundle": 39, "from": format!("B/1|{}", label(61)), "through": format!("B/1|{}", label(99)) }));
    rows.push(json!(format!("B/1|{}", label(100))));
    assert_eq!(out["rows"].as_array().unwrap(), &rows, "{out}");
    assert_eq!(out["role"], "linked");
}

#[test]
fn a_large_lens_reads_its_window_and_linked_slips_only() {
    let Some(out) = layout_js(r#"(() => {
        const tree = sideList(6764);
        const parent = 'B/1';
        const target = 'B/1|' + label(4000);
        const focus = 'B/1|' + label(6200);
        const options = { links: [target], expandAll: true };
        const { prefixSize, kidIndex, ...unindexed } = tree;
        const wide = tree.kids.get(parent);
        let reads = 0;
        tree.kids = new Map(tree.kids).set(parent, new Proxy(wide, {
          get(list, key, receiver) {
            if (typeof key === 'string' && /^\d+$/.test(key)) reads += 1;
            if (reads > 100) throw new Error('the lens scanned hidden siblings');
            return Reflect.get(list, key, receiver);
          },
        }));
        const rekeyed = {
          ...tree,
          prefixSize: new Map(tree.prefixSize),
          kidIndex: new Map(tree.kidIndex),
          structureRanges: new Map(tree.structureRanges),
          card: new Proxy(tree.card, {
            get(target, prop) {
              if (prop === Symbol.iterator || prop === 'entries' || prop === 'values' || prop === 'keys') {
                throw new Error('rekeyed lens iterated all tree.card entries');
              }
              const value = Reflect.get(target, prop, target);
              return typeof value === 'function' ? value.bind(target) : value;
            },
          }),
        };
        Object.defineProperty(tree, 'order', { get() { throw new Error('the lens read the tree order'); } });
        Object.defineProperty(rekeyed, 'order', { get() { throw new Error('the rekeyed lens read the tree order'); } });
        const view = L.focusLens(rekeyed, focus, options);
        const fallback = L.focusLens(unindexed, focus, options);
        const result = (v) => ({ ...v, index: [...v.index] });
        return {
          indexed: [prefixSize.get(parent).length, prefixSize.get(parent).at(-1), kidIndex.get(target)],
          same: JSON.stringify(result(view)) === JSON.stringify(result(fallback)),
          focus: view.index.get(focus), linked: view.index.get(target), bounds: view.bounds,
          bundles: view.nodes.filter((n) => n.kind === 'bundle').map((n) => [n.fromIndex, n.throughIndex, n.cards, n.anchor]),
          hot: view.edges.filter((e) => e.hot).map((e) => [e.from, e.to]),
        };
    })()"#) else {
        eprintln!("node is not installed; the layout module was not run");
        return;
    };
    assert_eq!(out["indexed"], json!([6765, 6764, 3999]));
    assert_eq!(out["same"], true);
    assert_eq!(out["focus"]["x"], 292);
    assert_eq!(out["focus"]["y"], 588);
    assert_eq!(out["linked"]["role"], "linked");
    assert_eq!(out["bounds"], json!({ "w": 596, "h": 1154 }));
    assert_eq!(out["bundles"], json!([[1, 3998, 3998, 3990], [4000, 6190, 2191, 6182], [6208, 6762, 555, 6216]]));
    assert_eq!(out["hot"], json!([["B", "B/1"], ["B/1", format!("B/1|{}", label(6200))]]));
}

#[test]
fn expansion_reaches_visible_branches_and_folds_the_rest_of_a_linked_branch() {
    let Some(out) = layout_js(r#"(() => {
        const cards = [...sideList(100).card.values()];
        const visible = 'B/1|b';
        const hidden = 'B/1|' + label(60);
        cards.push(card(visible + '|a', visible, 'side'), card(visible + '|a|a', visible + '|a', 'side'));
        cards.push(card(hidden + '|a', hidden, 'side'), card(hidden + '|b', hidden, 'side'));
        const tree = L.outline(cards, 'B');
        const view = L.focusLens(tree, 'B', { expandAll: true, links: [hidden + '|a'] });
        return {
          expanded: view.index.has(visible + '|a|a'),
          linkedFolded: view.index.get(hidden).folded,
          linked: view.index.get(hidden + '|a').role,
          hidden: view.index.has(hidden + '|b'),
          bundles: view.nodes.filter((n) => n.kind === 'bundle').map((n) => [n.count, n.cards]),
        };
    })()"#) else {
        eprintln!("node is not installed; the layout module was not run");
        return;
    };
    assert_eq!(out, json!({
        "expanded": true, "linkedFolded": 1, "linked": "linked", "hidden": false,
        "bundles": [[42, 42], [39, 39]],
    }));
}

#[test]
fn a_large_term_list_keeps_first_occurrences_and_mixed_links() {
    let Some(out) = layout_js(r#"(() => {
        const outbound = Array.from({ length: 2000 }, (_, i) => 'T/' + (i + 1));
        const mixed = outbound.at(-1);
        const links = [...outbound, ...outbound];
        links.indexOf = () => { throw new Error('edgeSplit scanned links for a duplicate'); };
        const source = {
          links, term_use_targets: outbound, ordinary_and_term: [mixed], kinds: { [outbound[0]]: 'refers' },
        };
        const inbound = ['ordinary', 'term', 'mixed', 'empty'];
        const summaries = new Map([
          ['focus', source], ['ordinary', { links: ['focus'] }],
          ['term', { links: ['focus'], term_use_targets: ['focus'] }],
          ['mixed', { links: ['focus'], term_use_targets: ['focus'], ordinary_and_term: ['focus'] }],
          ['empty', { term_use_targets: ['focus'] }],
        ]);
        const split = L.edgeSplit(source, true);
        const get = (at) => summaries.get(at);
        const edges = L.focusEdges(get, 'focus', outbound, inbound, true);
        const off = L.focusEdges(get, 'focus', outbound, inbound);
        return {
          ordinary: split.links, termsInOrder: split.terms.every((at, i) => at === outbound[i]),
          terms: split.terms.length, out: edges.out, in: edges.in, termIn: edges.termIn,
          termOut: edges.termOut.length, sameLens: JSON.stringify(edges.lens) === JSON.stringify(off.lens),
          termsOff: off.termOut.length + off.termIn.length,
        };
    })()"#) else {
        eprintln!("node is not installed; the layout module was not run");
        return;
    };
    assert_eq!(out["ordinary"], json!(["T/1", "T/2000", "T/1", "T/2000"]));
    assert_eq!(out["termsInOrder"], true);
    assert_eq!(out["terms"], 2000);
    assert_eq!(out["out"], json!(["T/1", "T/2000"]));
    assert_eq!(out["in"], json!(["ordinary", "mixed"]));
    assert_eq!(out["termIn"], json!(["term", "mixed", "empty"]));
    assert_eq!(out["termOut"], 2000);
    assert_eq!(out["sameLens"], true);
    assert_eq!(out["termsOff"], 0);
}

#[test]
fn the_portable_map_reads_resolution_sky_and_places() {
    let Some(out) = run_page_js("portable-rules.js", PORTABLE_RULES_JS, "rules", "", r#"(() => {
        const data = {
          format: 'zt-portable-export', version: 4, exported: { archive_revision: 17 },
          tree: { id: 'Book', root: 'Book', kind: 'literature', workspace: 'agent', title: 'Book' },
          cards: [
            { address: 'Book', kind: 'literature', edge: 'root', title: 'Book', links: ['Book/1', 'Book/1|a', 'Far/1'],
              term_use_targets: ['Book/1', 'Book/1|a'], ordinary_and_term: ['Book/1'] },
            { address: 'Book/1', parent: 'Book', kind: 'regular', edge: 'direct', title: 'One', workspace: 'human' },
            { address: 'Book/1|a', parent: 'Book/1', kind: 'regular', edge: 'side' },
          ],
          coordinates: [
            { coord_id: 'home', coord: 'Book/1', address: 'Book/1', state: 'in-package', edge: 'direct', is_filing: true },
            { coord_id: 'copy', coord: 'Book/2', address: 'Book/1', state: 'in-package', edge: 'direct', is_filing: false },
            { coord_id: 'retired', coord: 'Book/3', address: 'Book/1', state: 'missing', edge: 'direct', is_filing: false },
          ],
        };
        const ix = rules.open(data);
        const old = rules.open({ ...data, version: 2, exported: undefined, coordinates: undefined });
        const v3 = rules.open({
          ...data, version: 3, exported: undefined, coordinates: undefined,
          connection_tree: { handle: 'Book', stations: [
            { station: 'home', coord: 'Book/1', address: 'Book/1', state: 'in-package', edge: 'direct', is_filing: true },
            { station: 'copy', coord: 'Book/2', address: 'Book/1', state: 'in-package', edge: 'direct', is_filing: false },
          ] },
        });
        const ask = (path, opened = ix) => {
          const answer = rules.respond(opened, 'GET', '/api/' + path);
          if (answer.status !== 200) throw new Error(JSON.stringify(answer));
          return answer.body;
        };
        const { summary, ...exists } = ask('resolve?at=Book/1&summary=1');
        return {
          exists, summary, byCoord: ask('resolve?at=Book/2'), byPlace: ask('resolve?at=place:copy'),
          missingAtStatus: rules.respond(ix, 'GET', '/api/resolve').status,
          tooManyStatus: rules.respond(ix, 'GET', '/api/resolve?ats=' + Array.from({ length: 401 }, () => 'Book/1').join(',')).status,
          missing: ask('resolve?at=Book%2F1%7Cz%7C1'), gone: ask('resolve?at=Far/1'),
          directAncestor: ask('resolve?at=Book/42').ancestor,
          batch: ask('resolve?ats=Book/1,Far/1').resolved, sky: ask('sky'),
          sameTrees: JSON.stringify(ask('sky').trees) === JSON.stringify(ask('overview').trees),
          legacySkyRevision: ask('sky', old).archive_revision,
          places: ask('card?at=Book/1&places=1').places.map((p) => [p.coord_id, p.coord, p.is_filing, p.can_edit_coordinate, p.status]),
          v3Places: ask('card?at=Book/1&places=1', v3).places.map((p) => [p.coord_id, p.coord, p.is_filing]),
          defaultPlaces: Object.hasOwn(ask('card?at=Book/1'), 'places'),
          legacyPlaces: ask('card?at=Book/1&places=1', old).places,
        };
    })()"#) else {
        eprintln!("node is not installed; the portable rules were not run");
        return;
    };
    assert_eq!(out["exists"], json!({"exists": true, "address": "Book/1", "workspace": "human", "title": "One", "kind": "regular", "tree": "Book"}));
    assert_eq!(out["byCoord"], json!({"exists": true, "address": "Book/1", "workspace": "human", "title": "One", "kind": "regular", "tree": "Book", "coord_id": "copy"}));
    assert_eq!(out["byPlace"], out["byCoord"]);
    assert_eq!(out["missingAtStatus"], 400);
    assert_eq!(out["tooManyStatus"], 400);
    assert_eq!(out["v3Places"], json!([["home", "Book/1", true], ["copy", "Book/2", false]]));
    assert_eq!(out["summary"]["inbound"], 1);
    assert_eq!(out["batch"]["Book/1"], out["summary"]);
    assert_eq!(out["batch"]["Far/1"], Value::Null);
    assert_eq!(out["missing"], json!({"exists": false, "address": "Book/1|z|1", "ancestor": "Book/1"}));
    assert_eq!(out["gone"], json!({"exists": false, "address": "Far/1", "ancestor": null}));
    assert_eq!(out["directAncestor"], "Book/1");
    assert_eq!(out["sky"]["archive_revision"], 17);
    assert_eq!(out["sameTrees"], true);
    assert_eq!(out["sky"]["nodes"], json!([
        [0, "Book", null, "root", 0, "Book", [1], [1, 2]],
        [0, "Book/1", 0, "direct", 1, "One", [], []],
        [0, "Book/1|a", 1, "side", 1, "", [], []],
    ]));
    assert_eq!(out["legacySkyRevision"], 0);
    assert_eq!(out["places"], json!([
        ["home", "Book/1", true, false, "live"],
        ["copy", "Book/2", false, false, "live"],
    ]));
    assert_eq!(out["defaultPlaces"], false);
    assert_eq!(out["legacyPlaces"], json!([{"coord_id": "Book/1", "coord": "Book/1", "tree": "Book",
        "tree_role": "literature", "is_filing": true, "can_edit_coordinate": false, "status": "live"}]));
}

#[test]
fn m4_packed_constellation_preserves_native_connection_parentage_titles_and_bundles() {
    check_frontend(r#"await (async () => {
  const data = constellationFixture();
  const dom = constellationPage(data);
  const packed = await dom.open();
  const legacy = dom.page.ZtLayout.constellation(legacyConstellation(data), data.trees);
  const positions = (layout) => Array.from(layout.trees, (tree) =>
    [tree.id, tree.root, tree.x, tree.y, tree.r, tree.angle, tree.title]);
  const bundles = (edges) => Array.from(edges, ({ a, b, count }) => [a, b, count]);
  assert.equal(packed.R, legacy.R);
  assert.deepEqual(positions(packed), positions(legacy));
  assert.deepEqual(bundles(packed.bundles), bundles(legacy.bundles));
  assert.deepEqual(bundles(packed.termBundles), bundles(legacy.termBundles));
  assert.deepEqual(Array.from(packed.byTree.get('Book~1').edges), [0, 3, 3, 5]);
  assert.equal(packed.depth[5], 2);
  assert.equal(packed.byAddress.get('Book~1'), 0);
  assert.equal(packed.rows, data.nodes);
  for (const [idx, row] of data.nodes.entries()) {
    const node = legacy.pos.get(row[1]);
    assert.deepEqual([packed.x[idx], packed.y[idx], packed.depth[idx]], [node.x, node.y, node.depth]);
  }
  const { dot } = dom.skyProbe.pick(dom.event(packed.x[5], packed.y[5]));
  return { 'native Connection Card title and address survive picking': dot?.index === 5
    && dot.address === 'Book~1#2' && dot.tree === 'Book~1' && dot.title === 'Second connection' };
})()"#);
}

#[test]
fn m4_tree_disc_pick_matches_the_global_row_order_scan() {
    check_frontend(r#"await (async () => {
  const dom = constellationPage(constellationFixture());
  const { skyProbe, cam } = dom;
  const layout = await dom.open();
  const [topic, connection, book] = layout.trees;
  Object.assign(topic, { x: 30, y: 0, r: 25 });
  Object.assign(connection, { x: 0, y: 0, r: 25 });
  Object.assign(book, { x: 300, y: 0, r: 25 });
  layout.x = [0, 30, 300, 25, 325, 15, 17];
  layout.y.fill(0);
  Object.assign(cam, { x: 13, y: -21 });
  const brute = (x, y) => {
    let best = (11 / cam.k) ** 2;
    let dot = -1;
    for (let i = 0; i < layout.rows.length; i++) {
      const d = (layout.x[i] - x) ** 2 + (layout.y[i] - y) ** 2;
      if (d < Math.max(best, layout.dotR[i] ** 2)) { best = d; dot = i; }
    }
    const tree = layout.trees.find((t) => (t.x - x) ** 2 + (t.y - y) ** 2 <= (t.r + 6) ** 2);
    return [dot, tree?.id ?? null];
  };
  const pickAt = (x, y) => {
    const { dot, tree } = skyProbe.pick(dom.event(x, y));
    return [dot?.index ?? -1, tree?.id ?? null];
  };
  for (const [name, k, x, y, want] of [
    ['equal distances in overlapping discs favor the earlier row', 1, 21, 0, [3, '1']],
    ['a later radius hit replaces the closer earlier row', 1, 15.25, 0, [6, '1']],
    ['the rim padding accepts a dot beyond the disc at high zoom', 6, 330.5, 0, [4, 'Book']],
    ['zoomed-out hit radius reaches beyond every hovered disc', 0.2, 80, 0, [1, null]],
    ['empty sky has no hit', 1, 1000, 1000, [-1, null]],
  ]) {
    cam.k = k;
    assert.deepEqual(brute(x, y), want, name);
    assert.deepEqual(pickAt(x, y), want, name);
  }
  book.nodeIndices = { *[Symbol.iterator]() { throw new Error('scanned a disjoint tree'); } };
  return { 'disjoint tree dots are skipped': pickAt(21, 0)[0] === 3 };
})()"#);
}

#[test]
fn m4_portable_constellation_fills_and_rings_every_root() {
    check_frontend(r#"await (async () => {
  const rules = vm.runInNewContext(sources.portableRules + '\nZtPortableRules;', { URL, TextEncoder });
  const exported = rules.open({
    format: 'zt-portable-export', version: 4, exported: { archive_revision: 1 },
    tree: { id: 'Book', root: 'Book', kind: 'literature', workspace: 'human', title: 'Book' },
    cards: [
      { address: 'Book', kind: 'literature', edge: 'root', title: 'Book' },
      { address: 'Book/1', parent: 'Book', kind: 'regular', edge: 'direct', title: 'Chapter' },
      { address: 'Foreign', kind: 'literature', edge: 'root', title: 'Mounted foreign root' },
    ],
    coordinates: [
      { coord_id: 'root', coord: 'Book', address: 'Book', state: 'in-package', edge: 'root', is_filing: true },
      { coord_id: 'c1', coord: 'Book/1', address: 'Book/1', state: 'in-package', edge: 'direct', is_filing: true, parent_coord_id: 'root' },
      { coord_id: 'mount', coord: 'Book/1|a', address: 'Foreign', state: 'in-package', edge: 'side', is_filing: false, parent_coord_id: 'c1' },
    ],
  });
  const { status, body } = rules.respond(exported, 'GET', '/api/sky');
  assert.equal(status, 200);
  const dom = constellationPage(body, { portable: true });
  const layout = await dom.open();
  const roots = body.nodes.flatMap((row, index) => row[3] === 'root' ? [index] : []);
  assert.equal(roots.length, 2);
  assert.equal(layout.trees.length, 1);
  const rootArc = (index) => ['arc', layout.x[index], layout.y[index], layout.dotR[index]].join();
  return {
    'every root in the portable disc is filled, ringed, and selectable': roots.every((index) =>
      dom.paints.fills.some(({ path }) => path.length === 1 && path[0].join() === rootArc(index))
      && dom.paints.strokes.some(({ color, path }) => color === '--paper' && path.length === 1 && path[0].join() === rootArc(index))
      && dom.skyProbe.pick(dom.event(layout.x[index], layout.y[index])).dot?.index === index),
  };
})()"#);
}

#[test]
fn m4_constellation_hover_coalesces_and_cancels_animation_frames() {
    check_frontend(r#"await (async () => {
  const dom = constellationPage(constellationFixture());
  const { sky, skyProbe, label, canvas, paints } = dom;
  const { x, y } = await dom.open();
  const at = (idx) => dom.event(x[idx], y[idx]);
  const initialDraws = paints.draws;
  const initialRequests = dom.frameRequests();
  sky.hover(at(0));
  sky.hover(at(1));
  const latest = at(5);
  sky.hover(latest);
  Object.assign(latest, at(1));
  assert.equal(dom.frameRequests(), initialRequests + 1);
  assert.equal(skyProbe.picks(), 0);
  assert.equal(paints.draws, initialDraws);
  dom.nextFrame();
  assert.equal(skyProbe.picks(), 1);
  assert.equal(paints.draws, initialDraws + 1);
  assert.equal(label.children[1], 'Second connection');
  assert.equal(canvas.style.cursor, 'pointer');

  sky.hover(at(5));
  dom.nextFrame();
  assert.equal(skyProbe.picks(), 2);
  assert.equal(paints.draws, initialDraws + 1);

  sky.hover(at(1));
  sky.leave();
  const afterLeave = paints.draws;
  assert.equal(dom.frames.size, 0);
  dom.nextFrame();
  assert.equal(paints.draws, afterLeave);
  assert.equal(skyProbe.picks(), 2);
  assert.equal(label.hidden, true);
  assert.equal(canvas.style.cursor, '');

  sky.hover(at(1));
  sky.invalidate();
  assert.equal(dom.frames.size, 0);
  dom.nextFrame();
  return { 'invalidating cancels the queued pick and draw': skyProbe.picks() === 2 && paints.draws === afterLeave };
})()"#);
}

#[test]
fn m4_constellation_batches_dots_and_draws_legacy_nodes_and_link_sprays() {
    check_frontend(r#"await (async () => {
  const data = constellationFixture(80);
  const dom = constellationPage(data);
  const overview = { trees: data.trees, revision: 7, content_revision: 7, appearance_writes: 0, spread_writes: 0 };
  dom.page.takeOverview(overview, dom.page.treePrints(overview));
  const layout = await dom.open();
  const { fills, strokes } = dom.paints;
  const filledCircles = (paints) => paints.fills.flatMap((fill) => fill.path.filter(([cmd]) => cmd === 'arc'));
  assert.equal(fills.length, 3 * data.trees.length);
  assert.equal(filledCircles(dom.paints).length, data.trees.length + data.nodes.length);
  const batch = fills.find(({ path }) => path.length > 100);
  assert.equal(batch.path.length, 81 * 2);
  for (let i = 0; i < batch.path.length; i += 2) {
    const [, x, y, r] = batch.path[i + 1];
    assert.deepEqual(batch.path[i], ['move', x + r, y]);
  }
  assert.equal(strokes.flatMap((stroke) => stroke.path).filter(([cmd]) => cmd === 'line').length,
    data.nodes.length - data.trees.length);

  const { state } = dom.page;
  state.pointer = 'Book~1';
  dom.sky.draw();
  assert.ok(strokes.some((stroke) => stroke.color === '--pointer'
    && stroke.path.some(([cmd, x, y]) => cmd === 'arc' && x === layout.x[0] && y === layout.y[0])));
  state.pointer = 'Book~1#1';
  const sprayEnds = (color) => strokes.filter((stroke) => stroke.color === color)
    .flatMap((stroke) => stroke.path.filter(([cmd]) => cmd === 'curve').map((entry) => entry.slice(-2)));
  state.termEdges = false;
  dom.sky.draw();
  assert.deepEqual(sprayEnds('--ink-soft'), []);
  state.termEdges = true;
  dom.sky.draw();
  assert.deepEqual(sprayEnds('--link').slice(-2), [1, 4].map((idx) => [layout.x[idx], layout.y[idx]]));
  assert.deepEqual(sprayEnds('--ink-soft'), [1, 2].map((idx) => [layout.x[idx], layout.y[idx]]));
  assert.ok(strokes.some(({ color, dash }) => color === '--ink-soft' && dash.length === 2));

  await dom.page.api('tree/style', { tree: 'Book' });
  await dom.page.api('spreads', { doc: { current: null, spreads: [] } });
  const sameContent = { ...overview, revision: 8, appearance_writes: 1, spread_writes: 1 };
  dom.page.takeOverview(sameContent, dom.page.treePrints(sameContent));
  assert.equal(await dom.open(), layout);
  assert.equal(dom.requests.filter((path) => path === '/api/sky').length, 1);

  const legacy = constellationPage({
    trees: data.trees.map(({ tree, ...info }) => ({ ...info, id: tree })), nodes: legacyConstellation(data),
  }, { portable: true });
  const legacyLayout = await legacy.open();
  assert.equal(legacy.paints.fills.length, data.nodes.length + data.trees.length);
  assert.equal(filledCircles(legacy.paints).length, filledCircles(dom.paints).length);
  const dot = legacyLayout.byAddress.get('Book~1#2');
  assert.equal(legacy.skyProbe.pick(legacy.event(dot.x, dot.y)).dot?.title, 'Second connection');
  const empty = constellationPage({ trees: [], nodes: [] });
  assert.equal((await empty.open()).packed, true);
  return { 'empty packed archives draw no circles': filledCircles(empty.paints).length === 0 };
})()"#);
}

/// S3 (#241): the Map draws a Card only when it meets the camera's view plus a margin; a Card
/// straddling the edge is drawn, an empty view draws nothing. The view is the camera's world
/// rectangle (the plane scales from its top-left corner).
#[test]
fn the_map_draws_what_meets_the_view_and_its_margin() {
    let Some(out) = layout_js(
        "(() => {
           const n = (address, x, y) => ({ address, x, y, w: 100, h: 30 });
           const nodes = [n('in', 50, 50), n('edge', -90, 10), n('margin', 450, 50), n('far', 2000, 50), n('below', 50, 700)];
           const rect = L.worldRect({ x: -20, y: -40, k: 2 }, 800, 600);
           return {
             rect,
             bare: [...L.visible(nodes, rect, 0)].sort(),
             wide: [...L.visible(nodes, rect, 100)].sort(),
             none: [...L.visible(nodes, { x: 0, y: 0, w: 0, h: 0 }, 0)],
           };
         })()",
    ) else {
        eprintln!("node is not installed; the layout module was not run");
        return;
    };
    // Camera at (-20, -40) and scale 2 on an 800x600 viewport sees world x 10..410, y 20..320.
    assert_eq!(out["rect"], json!({ "x": 10, "y": 20, "w": 400, "h": 300 }));
    assert_eq!(out["bare"], json!(["edge", "in"]));
    assert_eq!(out["wide"], json!(["edge", "in", "margin"]));
    assert_eq!(out["none"], json!([]));
}

/// S2 (#240): a move glides only the Cards that move and that the eye can follow (on screen at
/// either end); an unchanged Card stays still; a move of more Cards than the limit snaps, as a
/// reduced-motion move does.
#[test]
fn a_move_glides_only_what_moves_on_screen_and_snaps_when_too_many_move() {
    let Some(out) = layout_js(
        "(() => {
           const g = (x, y) => ({ x, y, w: 100, h: 30 });
           const from = new Map([['still', g(0, 0)], ['moves', g(0, 40)], ['offscreen', g(5000, 0)], ['leaves', g(0, 80)]]);
           const to = new Map([['still', g(0, 0)], ['moves', g(0, 120)], ['offscreen', g(5000, 300)], ['enters', g(0, 200)]]);
           const rect = { x: 0, y: 0, w: 800, h: 600 };
           const plan = L.glidePlan(from, to, rect, 150);
           const many = new Map(); const later = new Map();
           for (let i = 0; i < 151; i += 1) { many.set('c' + i, g(0, i)); later.set('c' + i, g(0, i + 1)); }
           return { plan: { snap: plan.snap, moving: [...plan.moving].sort() }, many: L.glidePlan(many, later, rect, 150).snap,
                    limit: L.glidePlan(new Map([...many].slice(0, 150)), later, rect, 150).snap };
         })()",
    ) else {
        eprintln!("node is not installed; the layout module was not run");
        return;
    };
    // `enters` has no start (the render gives a new Card the place of its nearest shown ancestor
    // before it plans), `offscreen` never meets the view, and `still` does not move.
    assert_eq!(out["plan"], json!({ "snap": false, "moving": ["moves"] }));
    assert_eq!(out["many"], true, "151 moving Cards snap");
    assert_eq!(out["limit"], false, "150 still glide");
}

/// The Map's own code, from `const map = (() => {` to its closing `})();`.
fn map_js() -> &'static str {
    let start = APP_JS.find("  const map = (() => {").expect("the Map");
    let body = &APP_JS[start..];
    &body[..body.find("\n  })();\n").expect("end of the Map")]
}

/// S2 (#240): a move writes a card's class only when it changed, never reads the viewport's size
/// during a render, animates `transform` alone, and settles its marks with one timer; S3 (#241):
/// only the cards the camera sees have elements, and a pan or zoom culls on the next frame.
#[test]
fn a_map_move_writes_only_what_changed_and_draws_only_what_the_camera_sees() {
    let map = map_js();
    assert!(map.contains("if (el.ztBase === base) return;"), "the class guard");
    assert!(!map.contains("el.className = ['node'"), "no unconditional class write");
    assert!(!map.contains("clientWidth") && !map.contains("clientHeight"), "no layout read in a render");
    assert!(map.contains("const { w: vw, h: vh } = viewportSize();"));
    // A glide frame writes transforms only; sizes are set once, when an element is synced.
    let glide = &map[map.find("function glide(").unwrap()..];
    let glide = &glide[..glide.find("\n    }\n").unwrap()];
    assert!(glide.contains("place(geometry);") && !glide.contains("style.width") && !glide.contains("style.height"), "{glide}");
    let place = &map[map.find("function place(geometry)").unwrap()..];
    let place = &place[..place.find("\n    }\n").unwrap()];
    assert!(place.contains("el.style.transform = transform") && !place.contains("style.width"), "{place}");
    // One timer per render, not one per card.
    assert_eq!(map.matches("setTimeout(").count(), 1, "one settling timer");
    assert!(map.contains("const plan = ZtLayout.glidePlan(from, to,"));
    assert!(map.contains("if (fresh || plan.snap || reduceMotion())"));
    // Culling.
    assert!(map.contains("return ZtLayout.visible(placed, rect, margin(rect));"));
    assert!(map.contains("if (view.index.has(address)) el.remove(); // still in the lens, only out of view"));
    let camera = &APP_JS[APP_JS.find("  function applyCamera() {").unwrap()..];
    let camera = &camera[..camera.find("\n  }\n").unwrap()];
    assert!(camera.contains("if (onMap()) map.cameraMoved();"), "{camera}");
    // Bundles riffle without moving the Pointer.
    assert!(map.contains("if (bundle) { riffle(address); return; }"));
    assert!(map.contains("windows = { ...windows, [bundle.parent]: bundle.anchor };"));
    assert!(map.contains("links: arcs.lens, expandAll: state.expandAll, windows,"));
}

/// The cards keep their layout and style inside them, without clipping what they draw outside
/// (the pointer label, part labels, the Table tab); a bundle is drawn in theme ink alone, thicker
/// the more slips it holds.
#[test]
fn cards_contain_their_layout_and_bundles_use_theme_ink() {
    assert!(APP_CSS.contains("\n.node { contain: layout style; }"));
    assert!(!APP_CSS.contains("contain: layout style paint"), "paint containment would clip the labels");
    for thick in ["thick-1", "thick-2", "thick-3"] {
        let rule = APP_CSS
            .lines()
            .find(|line| line.starts_with(&format!(".node.bundle.{thick} ")))
            .unwrap_or_else(|| panic!("no {thick}"));
        assert!(rule.contains("var(--stock-edge)"), "{rule}");
    }
    let bundle_rules: Vec<&str> = APP_CSS.lines().filter(|line| line.starts_with(".node.bundle")).collect();
    assert!(bundle_rules.len() >= 6);
    for rule in bundle_rules {
        assert!(!rule.contains('#'), "theme tokens only: {rule}");
    }
}

/// A GUI `App` on a fresh archive in `root`.
fn app_at(root: &Path) -> App {
    App {
        root: root.to_path_buf(),
        token: "t".to_string(),
        port: 0,
        charts: Charts::default(),
        snapshots: Snapshots::new(root),
        projections: Projections::installed(),
        conn_list_cache: Mutex::default(),
        tree_cache: TreeCache::default(),
        sky_cache: SkyCache::default(),
    }
}

fn get(app: &App, path: &str, query: &[(&str, &str)]) -> Value {
    let query = query.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    app.route(&Method::Get, path, &query, &Value::Null)
        .unwrap_or_else(|error| panic!("{path}: {}", error.message))
}

/// A Topic `0/0` with `0/1` and three Side successors under it.
fn archive_with_sides() -> tempfile::TempDir {
    let temp = tempfile::tempdir().expect("tempdir");
    crate::initialize_database(temp.path()).expect("initialize");
    let root = temp.path();
    let owner = crate::Access::Owner;
    crate::ops::create_topic(root, owner, crate::Workspace::Human, "# 书\n").unwrap();
    for (kind, at, text) in [
        (crate::ops::Successor::Direct, "0/0", "# 一\n\n一。\n"),
        (crate::ops::Successor::Side, "0/1", "# 甲\n\n甲。\n"),
        (crate::ops::Successor::Side, "0/1", "# 乙\n\n乙。\n"),
        (crate::ops::Successor::Side, "0/1", "# 丙\n\n丙。\n"),
    ] {
        crate::ops::create_successor(root, owner, kind, at, crate::CardType::Idea, None, text).unwrap();
    }
    temp
}

/// S4 (#242): the reader's Card names how many Side successors it has and carries only the
/// first (the → key's target); the reorder step asks for all of them.
#[test]
fn a_card_read_carries_its_side_count_and_only_the_first_side() {
    let temp = archive_with_sides();
    let app = app_at(temp.path());
    let card = get(&app, "/api/card", &[("at", "0/1")]);
    assert_eq!(card["sides_count"], 3, "{card}");
    let sides: Vec<&str> = card["sides"].as_array().unwrap().iter().map(|s| s["address"].as_str().unwrap()).collect();
    assert_eq!(sides, ["0/1|a"]);
    let all = get(&app, "/api/card", &[("at", "0/1"), ("sides", "all")]);
    let sides: Vec<&str> = all["sides"].as_array().unwrap().iter().map(|s| s["address"].as_str().unwrap()).collect();
    assert_eq!(sides, ["0/1|a", "0/1|b", "0/1|c"]);
    assert_eq!(all["sides_count"], 3);
    // A Card with no Side successor says so.
    assert_eq!(get(&app, "/api/card", &[("at", "0/1|a")])["sides_count"], 0);
}

/// S4 (#242): a long generated list folds in the reader. More than sixty rows (or chips) show
/// fifty and a control for the rest; sixty or fewer show whole.
#[test]
fn a_long_reader_list_shows_fifty_of_more_than_sixty() {
    let Some(out) = layout_js("[0, 10, 60, 61, 1589].map((n) => L.foldRows(n))") else {
        eprintln!("node is not installed; the layout module was not run");
        return;
    };
    assert_eq!(
        out,
        json!([
            { "shown": 0, "hidden": 0 },
            { "shown": 10, "hidden": 0 },
            { "shown": 60, "hidden": 0 },
            { "shown": 50, "hidden": 11 },
            { "shown": 50, "hidden": 1539 },
        ])
    );
}

#[test]
fn lock_fault_line_warns_from_slim_overview_counts_before_history_loads() {
    let Some(out) = run_page_js("lock.js", LOCK_JS, "K", "", r#"(() => {
        const slim = {
          locks: [{ lock_id: 1, root: '7/0', tree: '7', workspace: 'human', seal: 'abc', seal_intact: false }],
          integrity: { ok: false, fault_count: 1, latched_count: 0 },
        };
        const panel = K.panel(slim);
        return { ok: panel.ok, faultCount: panel.faultCount, line: K.faultLine(slim) };
    })()"#) else {
        eprintln!("node is not installed; the lock module was not run");
        return;
    };
    assert_eq!(out, json!({"ok": false, "faultCount": 1, "line": "1 lock fault"}));
}

/// S4 (#242): the reader cuts a long table before it reaches the page and wires the rest only when
/// it is laid out; chip rows fold at the same bound; the reorder keys ask for every Side successor.
#[test]
fn the_reader_lays_out_long_lists_only_on_request() {
    let reader = &APP_JS[APP_JS.find("  function renderReader() {").unwrap()..];
    let reader = &reader[..reader.find("\n  }\n").unwrap()];
    let rendered = &APP_JS[APP_JS.find("  function renderedBody(card) {").unwrap()..];
    let rendered = &rendered[..rendered.find("\n  }\n").unwrap()];
    assert!(reader.contains("const md = renderedBody(card);"), "{reader}");
    assert!(rendered.contains("if (card.body.trim()) md.append(bodyNodes(card.html, card));"), "{rendered}");
    assert!(!reader.contains("md.innerHTML = card.html"));
    assert!(reader.contains("chipRow(card.outbound, (link) => (link.form ?? link.kind) === 'term' ? termUseChip(link) : chip(link))"));
    let body = &APP_JS[APP_JS.find("  function bodyNodes(html").unwrap()..];
    let body = &body[..body.find("\n  }\n").unwrap()];
    for part in [
        "const template = document.createElement('template');",
        "const fold = tail?.fold ?? ZtLayout.foldRows(body.rows.length);",
        "for (const row of rest || []) row.remove();",
        "wireMarkdown(row, card);",
        "text: `Show all ${all} rows`",
    ] {
        assert!(body.contains(part), "{part}: {body}");
    }
    let row = &APP_JS[APP_JS.find("  function chipRow(links, make, total = links.length, loadAll = null) {").unwrap()..];
    let row = &row[..row.find("\n  }\n").unwrap()];
    assert!(row.contains("links.slice(0, shown)") && row.contains("text: `+${hidden} more`"), "{row}");
    assert!(APP_JS.contains("(await api('card?at=' + enc(parent) + '&sides=all')).sides"));
    assert!(APP_CSS.contains(".btn.table-more"), "the table control has its place");
}

#[test]
fn card_read_cache_prevents_rejection_race_and_reuses_places_superset() {
    check_frontend(r#"await (async () => {
  const checks = {};
  const requests = [];
  const at = 'bk/1';
  const cold = 'bk/2';
  const hot = 'bk/3';
  const retry = 'bk/6';
  const obsolete = 'bk/7';
  const location = { hash: '#/card/' + encodeURIComponent(at) };
  const failures = [];
  let rejectCold;
  let deliverObsolete;
  let serverRevision;
  let serverTitle = 'Before refresh';
  let treeReads = 0;
  const page = loadApp('state, route, refresh, readSelection, cardAt, cardWith, stepCard, preparedTrees, cardCache', {
    AbortController, clearTimeout, location,
    history: { replaceState(_state, _title, hash) { if (hash) location.hash = hash; } },
    reportFailure: (message) => failures.push(message),
    async fetch(path) {
      const { pathname, searchParams: query } = new URL(path, 'http://test');
      const archive_revision = serverRevision ?? page.state.revision;
      if (pathname === '/api/overview') {
        return { ok: true, json: async () => ({ revision: archive_revision, fingerprint: `ov-${archive_revision}`, trees: [{ tree: 'bk', fingerprint: 'tree' }] }) };
      }
      if (pathname === '/api/connection') return { ok: true, json: async () => ({ trees: [], archive_revision }) };
      if (pathname === '/api/spreads') return { ok: true, json: async () => null };
      if (pathname === '/api/tree') {
        treeReads++;
        return { ok: true, json: async () => ({ tree: 'bk', root: 'bk', cards: [], archive_revision, fingerprint: 'tree' }) };
      }
      assert.equal(pathname, '/api/card');
      const address = query.get('at');
      requests.push(query);
      if (address === cold && !rejectCold) return new Promise((_, reject) => { rejectCold = reject; });
      if (address === retry && count(retry) === 1) throw new Error('first read failed');
      const card = {
        address, tree: 'bk', archive_revision, workspace: 'agent', title: serverTitle,
        via: query.get('via'),
        ...(query.has('places') ? { places: [] } : {}),
        ...(query.has('text') ? { text: '# Stored text' } : {}),
        ...(query.has('inbound') ? { inbound: ['bk/4'] } : {}),
        ...(query.has('sides') ? { sides: [{ address: 'bk/1|a' }, { address: 'bk/1|b' }] } : {}),
      };
      const response = { ok: true, json: async () => card };
      if (address === obsolete) return new Promise((resolve) => { deliverObsolete = () => resolve(response); });
      return response;
    },
  }, `nav.arrive = nav.remember = showPending = renderAll = () => {};
      renderTopbar = renderRail = renderStage = paintReader = paintReaderMapDetails = paintLocks = () => {};
      toast = reportFailure;`);
  const { state, route, refresh, readSelection, cardAt, cardWith, stepCard, preparedTrees, cardCache } = page;
  const revision = (n) => {
    Object.assign(state, { revision: n, contentRevision: n, overview: { revision: n }, card: null });
    preparedTrees.set('bk', { generation: 0, archive_revision: n, byAddress: new Map(),
      treeId: 'bk', rawTree: { archive_revision: n }, byCoord: new Map(), byCoordId: new Map(),
      preparedTree: { archive_revision: n } });
  };
  const select = () => readSelection({ kind: 'card', value: at }, new AbortController().signal);
  const count = (address) => requests.filter((query) => query.get('at') === address).length;

  revision(1);
  const selected = await select();
  const lean = await cardAt(at);
  checks['default cardAt reuses the reader answer with places'] = count(at) === 1
    && requests[0].get('places') === '1' && Array.isArray(lean.places) && lean.address === selected.pointer;
  checks['a different address has its own cache entry'] = (await cardAt(hot)).address === hot && count(hot) === 1;
  // Keep the fingerprint fixed. The revision must still separate the answers.
  revision(2);
  checks['a different revision has its own cache entry'] = (await cardAt(at)).archive_revision === 2;

  const shared = (head) => { state.card = { model: { head: { address: head } } }; };
  const beforeVia = count(at);
  shared('bk/4');
  const first = await select();
  shared('bk/5');
  const second = await select();
  shared('bk/4');
  const again = await select();
  checks['shared parts reuse only the answer for the same via'] = first.card.via === 'bk/4'
    && second.card.via === 'bk/5' && again.card.via === 'bk/4' && count(at) === beforeVia + 2;

  const side = { address: 'bk/1|a', parent: { address: at } };
  state.card = side;
  const normal = await cardAt(at);
  const beforeExpanded = count(at);
  for (let attempt = 0; attempt < 2; attempt++) {
    await cardWith(normal, 'text');
    await cardWith(normal, 'inbound');
    await stepCard(-1); // The first Side has nowhere to move once its siblings are read.
  }
  const expanded = requests.filter((query) => query.get('at') === at).slice(beforeExpanded);
  checks['text, all inbound and all sides bypass the cache on each read'] = expanded.length === 6
    && expanded.filter((query) => query.get('text') === '1').length === 2
    && expanded.filter((query) => query.get('inbound') === 'all').length === 2
    && expanded.filter((query) => query.get('sides') === 'all').length === 2;
  const afterExpanded = await cardAt(at);
  checks['expanded reads leave the default cache entry intact'] = count(at) === beforeExpanded + 6
    && !('text' in afterExpanded || 'inbound' in afterExpanded || 'sides' in afterExpanded);
  const failed = await cardAt(retry).then(() => false, () => true);
  checks['a failed current entry can be read again'] = failed
    && (await cardAt(retry).catch(() => null))?.address === retry && count(retry) === 2;

  cardCache.cards.clear();
  await cardAt(hot);
  const hotReads = count(hot);
  let bounded = false;
  // A FIFO cache would evict the first entry. Touch it before each insertion.
  for (let i = 0; i < 4096; i++) {
    await cardAt(hot);
    const size = cardCache.cards.size;
    await cardAt('fill/' + i);
    if (cardCache.cards.size === size) { bounded = size > 0; break; }
  }
  await cardAt(hot);
  checks['the cache is bounded and retains recently used entries'] = bounded && count(hot) === hotReads;

  const old = cardAt(cold).then(() => false, () => true);
  // Evict the first read while it is pending, preserving the revision, address and via.
  cardCache.cards.clear();
  const replacement = cardAt(cold).catch(() => null);
  await new Promise(setImmediate);
  const replaced = count(cold) === 2;
  rejectCold(new Error('late failure after eviction'));
  const rejected = await old;
  const fresh = await replacement;
  checks['a late rejection leaves the replacement for the same key cached'] = replaced && rejected
    && fresh !== null && (await cardAt(cold)) === fresh && count(cold) === 2;

  revision(1);
  await select();
  preparedTrees.delete('bk');
  serverRevision = 2;
  const beforeMove = count(at);
  state.navigation = { pending: false };
  await refresh({ revision: 2, trees: [{ tree: 'bk', root: 'bk', fingerprint: 'tree' }] });
  await route();
  checks['navigation after the catalog moves reads the Card and Map at the new content revision'] = !failures.length && treeReads > 0
    && count(at) === beforeMove + 1 && state.card?.archive_revision === 2 && state.tree?.archive_revision === 2;

  serverRevision = undefined;
  revision(2);
  // Reconcile the selected reader when the catalog reports a new content revision.
  location.hash = '#/card/' + encodeURIComponent(at);
  preparedTrees.delete('bk');
  await route();
  const beforeRefresh = count(at);
  serverTitle = 'After refresh';
  serverRevision = 3;
  await refresh({ revision: 3, content_revision: 3, fingerprint: 'moved', trees: [{ tree: 'bk', root: 'bk', fingerprint: 'tree' }] });
  checks['a content revision change reloads the selected Card on a legacy catalog'] = count(at) === beforeRefresh + 1
    && state.card?.title === 'After refresh';

  revision(5);
  const inFlight = cardAt(obsolete).then(() => null, (error) => error.code);
  revision(6);
  deliverObsolete();
  checks['a background Card reply from the previous revision rejects'] = await inFlight === 'archive_moved';
  return checks;
})()"#);
}

#[test]
fn highlighting_fixes_pending_chart_theory_unit_labels_and_study_via() {
    check_frontend(r#"await (async () => {
  const checks = {};
  function section(source, start, end) {
    const from = source.indexOf(start);
    const to = source.indexOf(end, from + start.length);
    assert.ok(from >= 0 && to >= 0, `missing source section ${start}`);
    return source.slice(from, to);
  }

  const sheet = section(sources.app, '    function open(figure,', '\n    }');
  checks['opening a different chart clears the previous hover target'] = /\blit\s*=\s*null\b/.test(sheet);

  class Element {
    constructor() {
      this.className = '';
      this.dataset = {};
      this.children = [];
      this.events = {};
      this.isConnected = true;
      this.classList = {
        contains: (name) => this.className.split(/\s+/).includes(name),
        toggle: (name, on) => {
          const classes = new Set(this.className.split(/\s+/).filter(Boolean));
          if (on) classes.add(name);
          else classes.delete(name);
          this.className = [...classes].join(' ');
        },
        add: (...names) => names.forEach((name) => this.classList.toggle(name, true)),
        remove: (...names) => names.forEach((name) => this.classList.toggle(name, false)),
      };
    }
    getAttribute() { return ''; }
    setAttribute() {}
    append(...nodes) { this.children.push(...nodes); }
    replaceChildren(...nodes) { this.children = nodes; }
    addEventListener(type, callback) { this.events[type] = callback; }
    contains(node) { return this === node || this.children.includes(node); }
    querySelectorAll() { return []; }
    closest(selector) { return this.matches(selector) ? this : null; }
    matches(selector) {
      return selector === '[data-zt]' ? Boolean(this.dataset.zt) : this.classList.contains(selector.slice(1));
    }
  }

  const navigation = { pending: true, pendingTarget: 'bk/1' };
  const mapRules = vm.runInNewContext(`
    ${section(sources.app, '    function setClass(', '\n    }')} }
    ${section(sources.app, '    function syncPending(', '\n    }')} }
    ({ setClass, syncPending });
  `, { state: { navigation } });
  const filing = Object.assign(new Element(), { dataset: { address: 'bk/1', coordId: 'home' } });
  const station = Object.assign(new Element(), { dataset: { address: 'bk/2', coordId: 'copy' } });
  const isPending = (node) => node.classList.contains('pending-target');
  const syncMarks = () => [filing, station].forEach((node) => mapRules.syncPending(node));
  syncMarks();
  mapRules.setClass(filing, 'node role-focus');
  checks['the filing address marks its node through a class change'] = isPending(filing) && !isPending(station);
  navigation.pendingTarget = 'place:copy';
  syncMarks();
  checks['a place route marks its coordinate ID'] = !isPending(filing) && isPending(station);
  navigation.pending = false;
  syncMarks();
  checks['the pending mark clears when navigation completes'] = !isPending(filing) && !isPending(station);

  const alias = '~7#4';
  const home = 'bk/4';
  const boxes = [alias, home].map((target) => Object.assign(new Element(), { dataset: { zt: target } }));
  const messages = [];
  const parent = { postMessage: (message) => messages.push(message) };
  const frameDocument = new Element();
  Object.assign(frameDocument, {
    createElement: () => new Element(), head: new Element(), documentElement: new Element(),
    querySelectorAll: (selector) => boxes.filter((box) => box.matches(selector)),
  });
  const frameWindow = Object.assign(new Element(), { ZT_LINKS: { [alias]: { home } } });
  vm.runInNewContext(sources.chart, { document: frameDocument, window: frameWindow, parent },
    { filename: 'chart-frame.js' });
  const light = (target) => frameWindow.events.message({ source: parent, data: { zt: 'hl', target } });
  const bothLit = () => boxes.every((box) => box.classList.contains('zt-hl'));
  light(alias);
  const aliasLit = bothLit();
  light(home);
  checks['chart highlight matches both the handle and its Home in either direction'] = aliasLit && bothLit();
  boxes.forEach((target) => frameDocument.events.mouseover({ target }));
  checks['chart hover reports the Home once across equivalent targets'] = messages.length === 1
    && messages[0].zt === 'hover' && messages[0].target === home;

  const geometry = { left: 0, top: 0, bottom: 20, width: 100, height: 20 };
  const frames = new Map();
  const timers = [];
  const requests = [];
  const studyHead = 'bk/8';
  const studyPart = 'bk/8|a';
  let finishStudyRead;
  let frameId = 0;
  let onResize;
  let field;
  let draws = 0;
  Element.prototype.getBoundingClientRect = function () {
    if (this === field) draws++;
    return geometry;
  };
  const doc = new Element();
  Object.assign(doc, {
    body: new Element(),
    querySelector: () => new Element(), createElement: () => new Element(),
    createElementNS: () => new Element(), createTreeWalker: () => ({ nextNode: () => false }),
  });
  const { theoryBoard, wireUnitReader, study, state } = loadApp('theoryBoard, wireUnitReader, study, state', {
    document: doc, Node: Element, NodeFilter: { SHOW_TEXT: 4 },
    requestAnimationFrame(callback) { frames.set(++frameId, callback); return frameId; },
    cancelAnimationFrame: (id) => frames.delete(id),
    setTimeout: (callback) => timers.push(callback),
    ResizeObserver: class {
      constructor(callback) { onResize = callback; }
      observe(node) { field = node; }
    },
    async fetch(path) {
      const query = new URL(path, 'http://test').searchParams;
      requests.push(query);
      if (query.get('at') === studyPart) {
        const card = { address: studyPart, archive_revision: state.revision };
        return new Promise((resolve) => { finishStudyRead = () => resolve({ ok: true, json: async () => card }); });
      }
      throw new Error('stop after observing the request');
    },
  });
  const units = [
    { address: 'bk/1', form: 'definition', title: 'Premise' },
    { address: 'bk/2', form: 'theorem', title: 'Result', cites: ['bk/1'] },
    { address: 'bk/3', form: 'theorem', title: 'Another result', cites: ['bk/2'] },
  ];
  theoryBoard({ model: { math: { order: units } } }, 'bk/1');
  const flushFrame = () => {
    const callbacks = [...frames.values()];
    frames.clear();
    callbacks.forEach((callback) => callback(0));
  };
  timers.splice(0).forEach((callback) => callback());
  flushFrame();
  const [threads, firstRow, secondRow, thirdRow] = field.children;
  const [open, nearby, pointed] = [firstRow, secondRow, thirdRow].map((row) => row.children[0].children[0]);
  field.events.pointerover({ target: pointed });
  const before = draws;
  for (let i = 0; i < 3; i++) onResize([{ target: field, contentRect: geometry }]);
  const deferred = draws === before;
  flushFrame();
  checks['theory redraws coalesce into one animation frame'] = deferred && draws === before + 1;
  const hotThreads = threads.children.filter((thread) => thread.classList.contains('hot'));
  checks['the pointed unit and its thread stay lit after a resize'] = pointed.classList.contains('here')
    && nearby.classList.contains('near') && !open.classList.contains('here')
    && hotThreads.length === 1 && hotThreads[0].dataset.to === 'bk/3';
  field.events.pointerleave();
  checks['leaving the theory board restores the open unit'] = open.classList.contains('here');

  const reader = new Element();
  const part = 'bk/1|a';
  const h1 = Object.assign(new Element(), { className: 'lchip', dataset: { label: 'H1' } });
  const h2 = Object.assign(new Element(), { className: 'lchip', dataset: { label: 'H2' } });
  const [slip, block] = ['mb-slip', 'mbn-node'].map((className) =>
    Object.assign(new Element(), { className, dataset: { at: part } }));
  reader.querySelectorAll = (selector) => {
    if (selector.includes('[data-at]')) {
      const names = selector.split(',').map((part) => part.trim().split(' ').at(-1).replace('[data-at]', ''));
      return [slip, block].filter((node) => names.some((name) => node.matches(name)));
    }
    if (selector === '[data-labels]') return [slip, block].filter((node) => node.dataset.labels);
    return [h1, h2].filter((chip) => selector === `.lchip[data-label="${chip.dataset.label}"]`);
  };
  let usedPartLabels = false;
  const model = {
    form: 'theorem', head: { address: 'bk/1' }, parts: [{ address: part }],
    math: { get part_labels() { usedPartLabels = true; return { [part]: ['H1'] }; } },
  };
  wireUnitReader(reader, { address: 'bk/1', model });
  reader.events.focusin({ target: h1 });
  const readSynchronously = usedPartLabels && slip.classList.contains('lchip-lift');
  checks['projected labels also lift a block-board node'] = block.dataset.labels === 'H1'
    && block.classList.contains('lchip-lift');
  reader.events.pointerover({ target: h2 });
  reader.events.pointerout({ target: h2 });
  checks['leaving a hovered label restores the keyboard-focused label'] = h1.classList.contains('on')
    && !h2.classList.contains('on') && slip.classList.contains('lchip-lift');
  await new Promise(setImmediate);
  const wiring = section(sources.app, '  function wireUnitReader(', '\n  }');
  const labels = section(sources.app, '  function wireLabels(', '\n  }');
  checks['provided part_labels are used synchronously without fetching unit parts'] = readSynchronously && !requests.length;
  checks['label queries stay inside their scope'] = !/\bdocument\.querySelector/.test(labels)
    && !/\bdocument\.querySelector(?:All)?\([^\n]*\.mb-slip/.test(wiring);

  state.card = { address: part, model: { ...model, head: { address: 'bk/3' } } };
  await study.open(part, undefined, { via: model.head.address }).catch(() => null);
  const entry = section(sources.app, '  const study =', '\n  })();');
  const callers = sources.app.split('\n').filter((line) => line.includes('study.open(card.address'));
  checks['Study opens a shared part in its current model'] = requests.at(-1)?.get('at') === part
    && requests.at(-1)?.get('via') === model.head.address
    && (/\bstate\.card\b/.test(section(entry, '    async function open(', '\n    }'))
      || (callers.length >= 2 && callers.every((line) => /\bvia\b|card\.model/.test(line))));
  const beforeReuse = requests.length;
  state.card = { address: part, model };
  await study.open(part).catch(() => null);
  const following = requests.slice(beforeReuse);
  checks['Study reuses the open Card when its model matches'] = following.some((query) => query.get('at') === model.head.address)
    && !following.some((query) => query.get('at') === part);

  const startStudy = (revision) => {
    state.revision = revision;
    state.card = { address: studyHead, archive_revision: revision, model: {
      form: 'theorem', head: { address: studyHead }, parts: [{ address: studyPart }], math: { study: [] },
    } };
    return study.open(studyHead).then(() => !study.isOpen(), () => false);
  };
  const staleStudy = startStudy(7);
  state.revision = 8;
  finishStudyRead();
  checks['Study abandons its load when the archive revision moves'] = await staleStudy;
  const closedStudy = startStudy(9);
  study.close();
  finishStudyRead();
  checks['closing Study cancels a pending load at the same revision'] = await closedStudy;
  return checks;
})()"#);
}

/// Two Topics: `0/0` with `0/1`, `0/2`, and `1/0` with `1/1`.
fn archive_with_two_trees() -> tempfile::TempDir {
    let temp = tempfile::tempdir().expect("tempdir");
    crate::initialize_database(temp.path()).expect("initialize");
    let root = temp.path();
    let owner = crate::Access::Owner;
    crate::ops::create_topic(root, owner, crate::Workspace::Human, "# 甲书\n").unwrap();
    crate::ops::create_topic(root, owner, crate::Workspace::Human, "# 乙书\n").unwrap();
    for (at, text) in [("0/0", "# 一\n\n一。\n"), ("0/1", "# 二\n\n二。\n"), ("1/0", "# 三\n\n三。\n")] {
        crate::ops::create_successor(root, owner, crate::ops::Successor::Direct, at, crate::CardType::Idea, None, text).unwrap();
    }
    temp
}

fn prints(app: &App) -> BTreeMap<String, String> {
    let overview = get(app, "/api/overview", &[]);
    let archive_id = overview["archive_id"].as_str().unwrap();
    let reset_gen = overview["reset_gen"].as_u64().unwrap();
    overview["trees"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tree| {
            let id = tree["tree_id"].as_str().unwrap();
            let rev = tree["tree_rev"].as_u64().unwrap();
            let fingerprint = tree["fingerprint"].as_str().unwrap();
            assert_eq!(fingerprint, format!("{archive_id}:{reset_gen}:{id}:{rev}"));
            (tree["tree"].as_str().unwrap().to_string(), fingerprint.to_string())
        })
        .collect()
}

/// S5 (#243) and M3: the graph keeps the Snapshot summaries, and the slim tree hydrates to
/// the same Card and Coordinate data used by the Map.
#[test]
fn cached_graph_and_tree_answers_equal_the_summaries() {
    let temp = archive_with_two_trees();
    let app = app_at(temp.path());
    let snapshot = app.snapshot().unwrap();
    let summaries: Vec<Value> = snapshot.cards.iter().map(|card| snapshot.summary(card)).collect();
    assert_eq!(get(&app, "/api/graph", &[])["nodes"], json!(summaries));
    let tree = get(&app, "/api/tree", &[("id", "0")]);
    let members: Vec<Value> = summaries.iter().filter(|s| s["tree"] == "0").cloned().collect();
    check_frontend(&format!("({})({tree}, {})", r#"(slim, full) => {
  const { page } = mapPage({ bindings: ', prepareTree' });
  const host = slim.homes[slim.tree_id];
  for (const card of full) card.can_style_card = host.can_style_tree;
  const legacy = { ...slim, homes: undefined, can_edit_coordinate: undefined, cards: full,
    coordinates: slim.coordinates.map((row) => {
      const home = slim.homes[row.home_tree_id];
      return { ...row, placement_id: row.coord_id, can_edit_placement: slim.can_edit_coordinate,
        home_tree_key: home.key, home_role: home.role, home_hue: home.hue, can_style_tree: home.can_style_tree };
    }),
  };
  const slimEntry = page.prepareTree(slim);
  const legacyEntry = page.prepareTree(legacy);
  const summary = (card) => {
    const { style_ids, tree_style_id, home_hue, can_style_tree, ...rest } = card;
    return { ...rest, facet: card.facet ?? null, emphasis: card.emphasis ?? null, level: card.level ?? null,
      form: card.form ?? null, head: card.head ?? null, term: card.term ?? null,
      lock: card.lock ?? null, restatement: Boolean(card.restatement) };
  };
  const compare = (a, b) => assert.deepEqual(JSON.parse(JSON.stringify(a)), JSON.parse(JSON.stringify(b)));
  compare(slim.cards.map(summary), full.map(summary));
  compare([...slimEntry.byCoordId.values()], [...legacyEntry.byCoordId.values()]);
  return {
    'slim summaries restore Home colors and permissions': slim.cards.every((card) => card.home_hue === host.hue
      && card.can_style_tree === host.can_style_tree),
    'the host keeps its appearance metadata': slimEntry.preparedTree.hue === host.hue
      && slimEntry.preparedTree.can_style_tree === host.can_style_tree,
  };
}"#, json!(members)));
    assert_eq!(tree["root"], "0/0");
    assert_eq!(tree["title"], "甲书");
    // The raw path sends exactly these values.
    let raw = app.raw_get("/api/graph", &BTreeMap::new()).expect("a raw route").unwrap_or_else(|e| panic!("{}", e.message));
    assert_eq!(serde_json::from_str::<Value>(&raw).unwrap(), get(&app, "/api/graph", &[]));
    let query = BTreeMap::from([("id".to_string(), "1".to_string())]);
    let raw = app.raw_get("/api/tree", &query).expect("a raw route").unwrap_or_else(|e| panic!("{}", e.message));
    assert_eq!(serde_json::from_str::<Value>(&raw).unwrap(), get(&app, "/api/tree", &[("id", "1")]));
    assert!(app.raw_get("/api/card", &BTreeMap::new()).is_none(), "other routes build their answers");
    let missing = BTreeMap::from([("id".to_string(), "9".to_string())]);
    assert!(app.raw_get("/api/tree", &missing).unwrap().is_err());
}

/// S5 (#243): a tree's fingerprint moves when, and only when, one of its summaries changes: an edit
/// inside it, or a Link into it from another tree (its inbound count changes).
#[test]
fn a_tree_fingerprint_moves_only_with_its_own_summaries() {
    let temp = archive_with_two_trees();
    let root = temp.path();
    let app = app_at(root);
    let first = prints(&app);
    assert_eq!(first.len(), 2);
    let edit = |at: &str, text: &str| {
        ops::edit(root, crate::Access::Owner, at, Some(text), TypeChange::default(), None).unwrap();
    };
    edit("0/2", "# 二\n\n二，改了。\n");
    let second = prints(&app);
    assert_ne!(second["0"], first["0"], "the edited tree moves");
    assert_eq!(second["1"], first["1"], "the other tree stays");
    edit("0/2", "# 二\n\n二，引 [[1/1]]。\n");
    let third = prints(&app);
    assert_ne!(third["0"], second["0"]);
    assert_ne!(third["1"], second["1"], "a Link into tree 1 changes its inbound count");
}

/// S5 (#243): after a change the page fetches the trees whose fingerprint moved or that are new,
/// and drops the trees that are gone; an unchanged box asks for nothing. An overview without tree
/// fingerprints (an older service) asks for the whole graph.
#[test]
fn the_page_refetches_only_the_trees_whose_fingerprint_moved() {
    let Some(out) = layout_js(
        "(() => {
           const old = { a: '1', b: '2', c: '3' };
           return {
             changed: L.changedTrees(old, { a: '1', b: '9', d: '4' }),
             same: L.changedTrees(old, { ...old }),
             first: L.changedTrees(null, { a: '1' }),
             older: L.changedTrees(old, { a: null, b: '2' }),
           };
         })()",
    ) else {
        eprintln!("node is not installed; the layout module was not run");
        return;
    };
    assert_eq!(out["changed"], json!({ "graph": false, "fetch": ["b", "d"], "drop": ["c"] }));
    assert_eq!(out["same"], json!({ "graph": false, "fetch": [], "drop": [] }));
    assert_eq!(out["first"], json!({ "graph": true, "fetch": [], "drop": [] }));
    assert_eq!(out["older"], json!({ "graph": true, "fetch": [], "drop": [] }));
}

/// Refresh and polling share the scoped catalog update.
#[test]
fn refresh_splices_changed_trees_into_the_page() {
    let refresh = &APP_JS[APP_JS.find("  async function refresh(").unwrap()..];
    let refresh = &refresh[..refresh.find("\n  }\n").unwrap()];
    let update = &APP_JS[APP_JS.find("  async function updateFromOverview(").unwrap()..];
    let update = &update[..update.find("\n  }\n").unwrap()];
    assert!(refresh.contains("updateFromOverview(overview, { followRemoved })"));
    for part in [
        "prunePreparedTrees(overview, prints);",
        "takeOverview(overview, prints);",
        "reconcileSelection({ changed, reset, followRemoved })",
    ] {
        assert!(update.contains(part), "{part}");
    }
    assert!(APP_JS.contains("state.prints = prints;"));
    assert!(!APP_JS.contains("api('graph')"), "the graph is never fetched on boot or refresh");
}

/// S6 (#244): while one request is held inside the server (a POST whose body has not all arrived),
/// another read is answered; stopping the pool frees every thread.
#[test]
fn a_held_request_does_not_hold_up_another_read() {
    use std::io::{Read, Write};
    use std::net::TcpStream;
    let temp = archive_with_sides();
    let server = Arc::new(Server::http("127.0.0.1:0").expect("bind"));
    let port = server.server_addr().to_ip().expect("ip").port();
    let mut app = app_at(temp.path());
    app.port = port;
    let pool = serve(&server, Arc::new(app)).expect("request threads");
    let mut held = TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(
        held,
        "POST /api/render HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-ZT-Token: t\r\nContent-Type: application/json\r\nContent-Length: 100\r\n\r\n{{\"text\""
    )
    .unwrap();
    held.flush().unwrap();
    thread::sleep(Duration::from_millis(200));
    let started = Instant::now();
    let mut read = TcpStream::connect(("127.0.0.1", port)).unwrap();
    read.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    write!(read, "GET /api/card?at=0%2F1 HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-ZT-Token: t\r\nConnection: close\r\n\r\n").unwrap();
    let mut answer = String::new();
    read.read_to_string(&mut answer).expect("the read is answered while the POST is held");
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    assert!(answer.contains("\"sides_count\":3"), "{answer}");
    assert!(started.elapsed() < Duration::from_secs(4));
    drop(held);
    pool.stop();
}

/// S6 (#244), #252: writes go one at a time on the writer lane: every POST is handed to it after
/// its body is read, so a slow client never holds the lane, and no POST is routed on a request
/// thread.
#[test]
fn writes_go_to_the_writer_lane_after_their_body() {
    let handle = &GUI_SOURCE[GUI_SOURCE.find("    fn handle(&self, mut request: Request, writes: &Writes) {").unwrap()..];
    let handle = &handle[..handle.find("\n    }\n").unwrap()];
    let body = handle.find("request.as_reader().read_to_string(&mut raw)").expect("the body read");
    let lane = handle.find("writes.send(write)").expect("the writer lane");
    let route = handle.find("let result = self.route(&method, &path, &query, &body);").expect("the route");
    assert!(body < lane && lane < route, "{handle}");
}

/// S8 (#246): the lens benchmark runs the shipped layout over a saved answer, reports the largest
/// lens per tree, and fails a bound that lens breaks.
#[test]
fn the_lens_bench_reports_the_largest_lens_and_enforces_its_bound() {
    let dir = tempfile::tempdir().expect("temp dir");
    let layout = dir.path().join("layout.js");
    fs::write(&layout, LAYOUT_JS).unwrap();
    // One Literature tree: B, B/1 and 1,600 Side successors.
    let mut cards = vec![
        json!({ "address": "B", "tree": "B", "parent": null, "edge": "root", "links": [], "kinds": {} }),
        json!({ "address": "B/1", "tree": "B", "parent": "B", "edge": "direct", "links": [], "kinds": {} }),
    ];
    for n in 1..=1600 {
        cards.push(json!({ "address": format!("B/1|{}", label(n)), "tree": "B", "parent": "B/1", "edge": "side", "links": [], "kinds": {} }));
    }
    let graph = dir.path().join("graph.json");
    fs::write(&graph, json!({ "nodes": cards }).to_string()).unwrap();
    let bench = Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/gui-bench/lens-bench.mjs");
    let run = |bound: &str| {
        std::process::Command::new("node")
            .arg(&bench)
            .arg(&graph)
            .args(["--bound", bound, "--every", "40", "--layout"])
            .arg(&layout)
            .output()
    };
    let Ok(ok) = run("200") else {
        eprintln!("node is not installed; the lens bench was not run");
        return;
    };
    assert!(ok.status.success(), "{}", String::from_utf8_lossy(&ok.stderr));
    let report: Value = serde_json::from_slice(&ok.stdout).unwrap();
    assert_eq!(report["ok"], true);
    assert_eq!(report["trees"][0]["cards"], 1602);
    assert!(report["trees"][0]["lens"].as_u64().unwrap() <= 23, "{report}");
    assert!(report["trees"][0]["whole"].as_u64().unwrap() <= 23, "{report}");
    let over = run("10").unwrap();
    assert_eq!(over.status.code(), Some(1), "a lens above the bound fails");
}

#[test]
fn coordinate_outline_matches_legacy_outline_and_indexes_structure() {
    let Some(out) = layout_js(r#"(() => {
        const assert = require('node:assert/strict');
        // The legacy page sent Side branches before the next Direct successor.
        const legacyCards = [
          card('B', null, 'root'),
          card('B/1', 'B', 'direct'),
          card('B/1|c', 'B/1', 'side'),
          card('B/1|c|a', 'B/1|c', 'side'),
          card('B/1|c/1', 'B/1|c', 'direct'),
          card('B/1|an', 'B/1', 'side'),
          card('B/2', 'B/1', 'direct'),
        ];
        const ids = new Map(legacyCards.map(({ address }, i) => [address, `p${i}`]));
        const id = (address) => address === null ? null : ids.get(address);
        const slots = new Map([['B/1|c', 3], ['B/1|an', 40], ['B/1|c|a', 1]]);
        const summaries = new Map(legacyCards.map(({ address }) => [address, {
          address, title: `Card ${address}`, links: [], kinds: {}, term_use_targets: [], ordinary_and_term: [],
        }]));
        const rows = [5, 4, 6, 2, 0, 3, 1].map((i) => {
          const { address, parent, edge } = legacyCards[i];
          return {
            coord_id: id(address), coord: address, parent_coord_id: id(parent), edge,
            slot: slots.get(address) ?? 0, home_address: address, card_id: `c${i}`,
            is_filing: true, status: 'live',
          };
        });
        const outline = L.coordinateOutline(rows, summaries, []);
        for (const key of [
          'root', 'order', 'card', 'kids', 'up', 'depth', 'size', 'prefixSize', 'kidIndex',
          'structureRanges', 'byCoordId', 'byCoord', 'byHome', 'coordinatesByCard',
          'filingByCardId', 'directOf', 'sidesOf', 'repeatCount', 'incidentEdges',
        ]) {
          assert.ok(key in outline, `missing outline field ${key}`);
        }

        const legacy = L.outline(legacyCards, 'B');
        const rekey = (map, convert = (value) => value) =>
          new Map([...map].map(([address, value]) => [id(address), convert(value)]));
        assert.equal(outline.root, id(legacy.root), 'root');
        assert.deepEqual(outline.order, legacy.order.map(id), 'order');
        assert.deepEqual(outline.kids, rekey(legacy.kids, (kids) => kids.map(id)), 'kids');
        assert.deepEqual(outline.up, rekey(legacy.up, id), 'up');
        for (const key of ['depth', 'size', 'prefixSize', 'kidIndex', 'structureRanges']) {
          assert.deepEqual(outline[key], rekey(legacy[key]), key);
        }
        assert.equal(outline.directOf.get(id('B/1')), id('B/2'));
        assert.equal(outline.up.get(id('B/2')), id('B'));
        assert.deepEqual(outline.sidesOf.get(id('B/1')), [id('B/1|c'), id('B/1|an')]);
        const view = L.focusLens(outline, id('B/1'), {});
        assert.equal(view.shownCount, view.nodes.filter((node) => node.kind !== 'bundle').length);

        // A long structural chain exceeds the JS call stack if walked recursively.
        const length = 20_000;
        const chain = Array.from({ length: length + 1 }, (_, i) => {
          const coord = i === 0 ? 'B' : `B/${i}`;
          return {
            coord_id: `line${i}`, coord, parent_coord_id: i === 0 ? null : `line${i - 1}`,
            edge: i === 0 ? 'root' : 'direct', slot: 0, home_address: coord,
            card_id: `line-card${i}`, is_filing: true, status: 'live',
          };
        });
        const deep = L.coordinateOutline(chain, null, []);
        const tail = `line${length}`;
        assert.equal(deep.order.length, length + 1);
        assert.equal(deep.order.at(-1), tail);
        assert.deepEqual(deep.structureRanges.get('line0'), { start: 0, end: length + 1 });
        assert.deepEqual(deep.structureRanges.get(tail), { start: length, end: length + 1 });
        const windowed = L.focusLens(deep, 'line1', {});
        assert.ok(windowed.nodes.some((node) => node.kind === 'bundle'));
        assert.equal(windowed.shownCount, windowed.nodes.filter((node) => node.kind !== 'bundle').length);

        const sideChain = Array.from({ length: 5001 }, (_, i) => ({
          coord_id: `s${i}`, coord: i === 0 ? 'B' : 'B/1' + '|a'.repeat(i - 1),
          parent_coord_id: i === 0 ? null : `s${i - 1}`,
          edge: i === 0 ? 'root' : i === 1 ? 'direct' : 'side', slot: i < 2 ? 0 : 1,
          home_address: `B/${i}`, card_id: `side-card${i}`, is_filing: true, status: 'live',
        }));
        const deepSide = L.coordinateOutline(sideChain, null, []);
        assert.equal(deepSide.order.length, 5001);
        assert.equal(deepSide.depth.get('s5000'), 5000);
        const deepest = L.focusLens(deepSide, 's5000', {});
        assert.equal(deepest.shownCount, 5001);
        assert.equal(deepest.index.get('s5000')?.role, 'focus');
        return true;
    })()"#) else {
        eprintln!("node is not installed; the layout module was not run");
        return;
    };
    assert_eq!(out, true);
}

#[test]
fn topbar_bounds_breadcrumbs_for_a_deep_direct_chain() {
    check_frontend(r#"(() => {
  const { page, element } = mapPage({ bindings: ', renderTopbar' });
  const rows = Array.from({ length: 101 }, (_, i) => mapCoordinate(
    `p${i}`, i === 0 ? 'B' : `B/${i}`, i === 0 ? null : `p${i - 1}`, i === 0 ? 'root' : 'direct',
  ));
  mapTree(page, rows, { root_coord_id: 'p0' });
  mapFocus(page.state, 'p100');
  page.renderTopbar();
  const [workspace, root, ...crumbs] = element('#trail').children;
  const entries = crumbs.filter((node) => node.textContent !== '›');
  return {
    'the trail keeps the workspace and ROOT controls': workspace.classList.contains('ws-tag') && root.textContent === 'ROOT',
    'deep breadcrumbs keep the tree root, ellipsis, and three latest coordinates as suffixes':
      entries.length <= 7 && crumbs.length === 2 * entries.length
      && entries.map((node) => node.textContent).join() === 'B,…,/98,/99,/100'
      && entries.at(-1).classList.contains('cur'),
  };
})()"#);
}

#[test]
fn p0_07_literature_rename_to_longer_and_shorter_key_keeps_breadcrumb_abbrev() {
    check_frontend(r#"(() => {
  const checks = {};
  for (const [before, after] of [['Old', 'LongerNewName'], ['LongName', 'S']]) {
    const { page, element, nextFrame } = mapPage({
      bindings: ', renderTopbar, prepareTree, setMapTree, stationSelection',
    });
    const { state, map, mapProbe } = page;
    const parent = integrationTree(before, 1, mapBookRows(before));
    const child = m6ConnectionTree(before + '~1', parent, 1);
    const root = child.coordinates[0];
    const card = integrationCard(root.home_address, child.tree, 1, {
      card_id: root.card_id, places: [m6Place(child, root)],
    });
    const prepared = page.prepareTree(child);
    state.overview = integrationOverview(1, parent, child);
    state.overviewTreesById.set(parent.tree_id, parent);
    page.setMapTree(prepared);
    Object.assign(state, page.stationSelection(prepared, prepared.byCoordId.get(root.coord_id), card));

    const breadcrumb = () => element('#trail').querySelector('.cur')?.textContent;
    const mapLabel = () => mapProbe.els.get(root.coord_id)?.querySelector(`[data-address="${root.coord}"]`)
      ?.querySelector('.addr-text')?.textContent;
    page.renderTopbar();
    map.render();
    nextFrame();
    assert.equal(breadcrumb(), '~1/0');
    assert.equal(mapLabel(), '~1/0');

    // The catalog takes the new Citation key under the same UUID. The child keeps its issued Handle.
    const renamed = { ...parent, tree: after, root: after, archive_revision: 2 };
    state.overview = integrationOverview(2, renamed, child);
    state.overviewTreesById.set(parent.tree_id, renamed);
    page.renderTopbar();
    map.reset();
    map.render();
    nextFrame();
    const crumbs = element('#trail').children;
    checks[before + ' → ' + after + ' shows the renamed parent and the permanent ~1/0 root label'] =
      crumbs.some((crumb) => crumb.textContent === after && crumb.getAttribute('href') === '#/card/' + after)
      && breadcrumb() === '~1/0' && element('#trail').querySelector('.cur').getAttribute('title') === root.coord;
    checks[before + ' → ' + after + ' keeps the ~1/0 Map stamp with its permanent copy address'] =
      mapLabel() === '~1/0';
  }
  return checks;
})()"#);
}

#[test]
fn coordinate_outline_handles_repeated_missing_and_connection_edges() {
    let Some(out) = layout_js(r#"(() => {
        const assert = require('node:assert/strict');
        const rows = [
          { coord_id: 'r0', coord: '~1/0', parent_coord_id: null, edge: 'root',
            card_id: 'c-root', home_address: '~1', status: 'live', is_filing: true },
          { coord_id: 's2', coord: '~1/1', parent_coord_id: 'r0', edge: 'direct',
            card_id: 'c-shared', home_address: 'B/1', status: 'live', is_filing: false },
          { coord_id: 's1', coord: '~1/2', parent_coord_id: 's2', edge: 'direct',
            card_id: 'c-shared', home_address: 'B/1', status: 'live', is_filing: true },
          { coord_id: 's3', coord: '~1/3', parent_coord_id: 's1', edge: 'direct',
            card_id: 'c-retired', home_address: 'B/1', status: 'missing', is_filing: false,
            title: 'Retired title' },
        ];
        const connection = (connection_id, direction, from, to) => ({
          connection_id, direction, from_coord_id: from, to_coord_id: to,
          from: { coord_id: from }, to: { coord_id: to },
        });
        const connections = [
          connection('directed', 'directed', 's1', 's2'),
          connection('neutral', 'neutral', 's2', 's1'),
          connection('self', 'directed', 's1', 's1'),
        ];
        const outline = L.coordinateOutline(rows, null, connections);
        assert.equal(outline.repeatCount.get('c-shared'), 2);
        const liveOccurrences = outline.coordinatesByCard.get('B/1')
          .filter((row) => row.status === 'live').map((row) => row.coord_id).sort();
        assert.deepEqual(liveOccurrences, ['s1', 's2']);
        assert.equal(outline.byHome.get('B/1'), 's1', 'prefer the filing station even when it follows a mount');
        assert.deepEqual(outline.card.get('s1').links, ['s2'], 'collapse parallel links and filter the self-link');
        const incident = outline.incidentEdges.get('s1');
        assert.equal(incident.length, 2);
        assert.deepEqual(incident.map((edge) => edge.connection_id).sort(), ['directed', 'neutral']);
        const missing = outline.card.get('s3');
        assert.equal(missing.station.status, 'missing');
        assert.deepEqual(missing.links, []);

        const summaries = new Map([
          ['~1', { address: '~1', title: 'Host', links: ['B/1', 'Elsewhere/9'],
            kinds: { 'B/1': 'illustrates', 'Elsewhere/9': 'refers' },
            term_use_targets: ['B/1', 'Elsewhere/9'], ordinary_and_term: ['B/1', 'Elsewhere/9'] }],
          ['B/1', { address: 'B/1', title: 'Live title', links: ['~1'],
            kinds: { '~1': 'refers' }, term_use_targets: ['~1'], ordinary_and_term: ['~1'] }],
        ]);
        // Move the filing flag to the first occurrence to exercise both encounter orders.
        const summaryRows = rows.map((row) => row.card_id === 'c-shared'
          ? { ...row, is_filing: row.coord_id === 's2' } : row);
        const withSummaries = L.coordinateOutline(summaryRows, summaries, []);
        const host = withSummaries.card.get('r0');
        assert.deepEqual(host.links, ['s2', 'Elsewhere/9']);
        assert.deepEqual({ ...host.kinds }, { s2: 'illustrates', 'Elsewhere/9': 'refers' });
        assert.deepEqual(host.term_use_targets, ['s2', 'Elsewhere/9']);
        assert.deepEqual(host.ordinary_and_term, ['s2', 'Elsewhere/9']);
        assert.equal(withSummaries.card.get('s2').title, 'Live title');
        const retired = withSummaries.card.get('s3');
        assert.equal(retired.title, 'Retired title');
        assert.deepEqual(retired.links, []);
        return true;
    })()"#) else {
        eprintln!("node is not installed; the layout module was not run");
        return;
    };
    assert_eq!(out, true);
}

#[test]
fn lens_bench_supports_station_projection_and_reports_snap_metrics() {
    let dir = tempfile::tempdir().expect("temp dir");
    let layout = dir.path().join("layout.js");
    fs::write(&layout, LAYOUT_JS).expect("layout module");
    let mut coordinates = vec![
        json!({ "coord_id": "r0", "coord": "B~1/0", "edge": "root", "parent_coord_id": null,
            "slot": 0, "card_id": "c0", "home_address": "B~1", "status": "live", "is_filing": true }),
        json!({ "coord_id": "s1", "coord": "B~1/1", "edge": "direct", "parent_coord_id": "r0",
            "slot": 0, "card_id": "c1", "home_address": "B/1", "status": "live", "is_filing": false }),
    ];
    for n in 2..=200 {
        let slot = n * 3;
        coordinates.push(json!({
            "coord_id": format!("s{n}"), "coord": format!("B~1/1|{}", label(slot)),
            "edge": "side", "parent_coord_id": "s1", "slot": slot,
            "card_id": format!("c{n}"), "home_address": format!("B/{n}"),
            "status": "live", "is_filing": false,
        }));
    }
    let fixture = dir.path().join("stations.json");
    fs::write(
        &fixture,
        json!({ "tree": "B~1", "role": "connection", "root_coord_id": "r0",
            "coordinates": coordinates, "connections": [] }).to_string(),
    )
    .expect("station projection fixture");

    let bench = Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/gui-bench/lens-bench.mjs");
    let run = |bound: &str| {
        std::process::Command::new("node")
            .arg(&bench)
            .arg(&fixture)
            .args(["--bound", bound, "--every", "20", "--layout"])
            .arg(&layout)
            .output()
    };
    let ok = match run("200") {
        Ok(output) => output,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            eprintln!("node is not installed; the lens bench was not run");
            return;
        }
        Err(error) => panic!("could not start the lens bench: {error}"),
    };
    assert!(ok.status.success(), "{}", String::from_utf8_lossy(&ok.stderr));
    let report: Value = serde_json::from_slice(&ok.stdout).expect("lens bench report");
    assert_eq!(report["ok"], true, "{report}");
    let tree = &report["trees"][0];
    assert_eq!(tree["tree"], "B~1", "{report}");
    assert_eq!(tree["cards"], 201, "{report}");
    let lens = tree["lens"].as_u64().expect("integer lens size");
    let whole = tree["whole"].as_u64().expect("integer whole-tree lens size");
    let outline_ms = tree["outlineMs"].as_f64().expect("outline time in milliseconds");
    let dest_visible = tree["destVisible"].as_u64().expect("integer destination visible count");
    assert!((11..=200).contains(&lens), "{report}");
    assert!(outline_ms >= 0.0, "{report}");
    assert!((1..=whole).contains(&dest_visible), "{report}");
    assert!(tree["snap"].is_boolean(), "{report}");

    let over = run("10").expect("run the lens bench with a smaller bound");
    assert_eq!(over.status.code(), Some(1), "{}", String::from_utf8_lossy(&over.stderr));
    let over_report: Value = serde_json::from_slice(&over.stdout).expect("over-bound lens bench report");
    assert_eq!(over_report["ok"], false, "{over_report}");

    // Mirror the branching Map fixture. Expanding opens hundreds of arrivals from visible branches.
    let mut branching = coordinates[..2].to_vec();
    for i in 1..=98 {
        let branch = format!("branch{i}");
        let path = format!("B~1/1|{}", label(i));
        branching.push(json!({
            "coord_id": branch, "coord": path, "parent_coord_id": "s1", "edge": "side", "slot": i,
            "card_id": branch, "home_address": path, "status": "live", "is_filing": true,
        }));
        let children = match i {
            50 => 0,
            49 => 14,
            _ => 18,
        };
        for j in 1..=children {
            let id = format!("{branch}-{j}");
            let coord = format!("{path}|{}", label(j));
            branching.push(json!({
                "coord_id": id, "coord": coord, "parent_coord_id": branch, "edge": "side", "slot": j,
                "card_id": id, "home_address": coord, "status": "live", "is_filing": true,
            }));
        }
    }
    fs::write(
        &fixture,
        json!({ "tree": "B~1", "role": "connection", "root_coord_id": "r0",
            "coordinates": branching, "connections": [] }).to_string(),
    )
    .expect("branching station projection fixture");
    let output = run("200").expect("run the lens bench with the branching fixture");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let report: Value = serde_json::from_slice(&output.stdout).expect("branching lens bench report");
    let tree = &report["trees"][0];
    assert_eq!(tree["cards"], 1842, "{report}");
    assert_eq!(tree["snap"], true, "the branching expansion must snap like the Map: {report}");
}

#[test]
fn map_render_snaps_before_sync_cancels_glide_and_avoids_stage_reflow() {
    check_frontend(r#"(() => {
  const dom = mapPage();
  const { page, element } = dom;
  const { state, map, mapProbe: probe, camera, ZtLayout: L } = page;
  const bar = element('.stage-bar');
  const switcher = element('#subtree-switcher');
  bar.height = 72;
  switcher.height = 34;
  void page.boot();
  dom.resize();

  const letter = (slot) => {
    let name = '';
    for (let n = slot; n > 0; n = Math.floor((n - 1) / 26)) name = String.fromCharCode(97 + (n - 1) % 26) + name;
    return name;
  };
  const rows = [mapCoordinate('r0', 'B', null, 'root'), mapCoordinate('main', 'B/1', 'r0', 'direct')];
  for (let i = 1; i <= 98; i++) {
    const branch = `branch${i}`;
    const path = 'B/1|' + letter(i);
    rows.push(mapCoordinate(branch, path, 'main', 'side', { slot: i }));
    // The focus branch is shallow. The other branches open up widely in Whole tree.
    const children = i === 50 ? 0 : i === 49 ? 14 : 18;
    for (let j = 1; j <= children; j++) {
      rows.push(mapCoordinate(`${branch}-${j}`, `${path}|${letter(j)}`, branch, 'side', { slot: j }));
    }
  }
  assert.equal(rows.length, 1842);
  mapTree(page, rows);
  attachMapSubtree(state);
  mapFocus(state, 'branch49');
  page.renderStage();
  dom.nextFrame();
  dom.nextFrame();
  const collapsed = probe.snapshot().view.nodes.length;
  const checks = { 'the initial focus lens stays small': collapsed >= 20 && collapsed <= 40 };

  const glidePlan = L.glidePlan;
  const plans = [];
  L.glidePlan = (from, to, ...args) => {
    const plan = glidePlan(from, to, ...args);
    plans.push({ from, to, plan });
    return plan;
  };
  dom.layoutReads.length = 0;
  const queued = new Set(dom.frames.keys());
  mapFocus(state, 'branch50');
  map.render();
  const staleRaf = [...dom.frames].find(([id]) => !queued.has(id))?.[1];
  checks['a small move queues a real glide'] = probe.snapshot().gliding && !!staleRaf && plans.at(-1)?.plan.snap === false;

  const hovered = probe.els.get('branch1');
  hovered?.emit('pointerenter');
  const oldCamera = { ...camera.map };
  const snapRequests = dom.frameRequests();
  dom.added.length = 0;
  dom.synced.length = 0;
  state.expandAll = true;
  map.render();
  const { from, to, plan } = plans.at(-1);
  const target = probe.cameraTarget(oldCamera.k);
  const want = probe.inView(to, target);
  const source = probe.inView(from, oldCamera);
  const sameKeys = (actual, expected) => actual.size === expected.size && [...actual].every((key) => expected.has(key));
  checks['the real layout hits the snap limit and has offscreen arrivals'] = plan.snap && plan.moving.size > 150
    && [...source].filter((key) => !want.has(key)).length > 100
    && probe.snapshot().view.nodes.length > want.size;
  const destination = new Set([...want].map((key) => probe.els.get(key)));
  checks['the snap creates and syncs only destination-visible nodes'] = dom.synced.length > 0
    && dom.synced.every((keys) => sameKeys(keys, want)) && sameKeys(new Set(probe.els.keys()), want)
    && dom.added.length > 0 && dom.added.every((node) => destination.has(node) && element('#nodes').children.includes(node));
  checks['a snap drops hover when its occurrence leaves the viewport'] = !!hovered && !want.has('branch1')
    && probe.snapshot().hovered == null;
  checks['the snap lands immediately without a cull frame'] = !probe.snapshot().gliding
    && Object.keys(target).every((key) => camera.map[key] === target[key]) && dom.frameRequests() === snapRequests;
  const onScreen = () => JSON.stringify([
    camera.map, element('#plane').style.transform,
    element('#nodes').children.map((node) => [node.dataset.coordId, node.className, node.style.transform]),
    element('#edges').children.map((path) => [path.getAttribute('class'), path.getAttribute('d')]),
  ]);
  const landed = onScreen();
  const drawn = probe.snapshot().drawn;
  const drawnGeometry = JSON.stringify([...drawn]);
  const requestsAfterSnap = dom.frameRequests();
  staleRaf?.(page.performance.now() + 500);
  checks['the old RAF cannot overwrite the snap'] = !!staleRaf && onScreen() === landed
    && probe.snapshot().drawn === drawn && JSON.stringify([...drawn]) === drawnGeometry
    && dom.frameRequests() === requestsAfterSnap;
  checks['render never reads either stage element for layout'] = dom.layoutReads.length === 0;

  const beforePan = dom.frameRequests();
  camera.map.x += 48;
  page.applyCamera();
  checks['an interactive camera move still queues a cull'] = dom.frameRequests() === beforePan + 1;
  dom.nextFrame();
  dom.layoutReads.length = 0;
  map.fit();
  checks['fit never reads either stage element for layout'] = dom.layoutReads.length === 0;
  dom.nextFrame();

  // GUI-02: the stage header lies in the page above the viewport, so the camera's top margin is
  // the same whatever the header's height or the switcher's state.
  checks['the header above the viewport leaves a fixed top margin'] = !switcher.hidden && probe.stageTop() === 20;
  bar.height = 44;
  page.setMode('table');
  dom.resize();
  checks['a hidden switcher keeps the same margin on the Table'] = switcher.hidden && probe.stageTop() === 20;
  bar.height = 82;
  switcher.height = 36;
  page.setMode('map');
  dom.resize();
  checks['returning from the Table keeps the same margin'] = !switcher.hidden && probe.stageTop() === 20;
  bar.height = 78;
  page.setMode('constellation');
  dom.resize();
  checks['a tall header in the Constellation keeps the same margin'] = switcher.hidden && probe.stageTop() === 20;
  bar.height = 88;
  switcher.height = 39;
  page.setMode('map');
  dom.resize();
  checks['returning from the Constellation keeps the same margin'] = !switcher.hidden && probe.stageTop() === 20;

  map.fit();
  assert.ok(probe.snapshot().gliding && dom.frames.size > 0, 'a real glide is queued before leaving the Map');
  Object.assign(state, { card: null, conn: null, activeCoordId: null, outline: null, tree: null, prepared: null });
  page.renderStage();
  const stoppedAtRoot = !probe.snapshot().gliding;
  const rootDrawn = probe.snapshot().drawn;
  assert.doesNotThrow(() => dom.nextFrame(16));
  checks['leaving for ROOT stops the glide and its queued frame cannot redraw the Map'] = stoppedAtRoot
    && !probe.snapshot().gliding && probe.snapshot().drawn === rootDrawn && element('#plane').hidden;
  return checks;
})()"#);
}

#[test]
fn crossings_controls_hide_when_empty_and_ignore_hidden_source_filter() {
    check_frontend(r#"(() => {
  let picker;
  const dom = mapPage({
    bindings: ', prepareTree, setMapTree, crossingExits, jumpToCrossing',
    globals: { recordPicker: (anchor, label, choices) => { picker = { anchor, label, choices }; } },
    setup: 'openSubtreePicker = recordPicker;',
  });
  const { page, element } = dom;
  const { state, CONN } = page;
  const tree = mapTree(page, mapBookRows(), { crossings: {} });
  attachMapSubtree(state);
  mapFocus(state, 'c1');
  state.crossEdges = true;
  page.renderCrossingSource();
  page.renderStage();
  dom.nextFrame();
  const source = element('#cross-source');
  const toggle = element('#cross-toggle');
  const checks = {
    'an empty projection hides both controls': source.hidden && toggle.hidden,
    'a hidden chooser still contains the attached subtree': source.options.some((option) => option.value === 'tid-s1'),
  };

  const calls = [];
  const visibleCrossings = CONN.visibleCrossings;
  CONN.visibleCrossings = (...args) => { calls.push(args); return visibleCrossings(...args); };
  const crossingCandidates = CONN.crossingCandidates;
  CONN.crossingCandidates = (index, drawn, pathOf, sourceId) => {
    calls.push([index, null, null, true, sourceId]);
    return crossingCandidates(index, drawn, pathOf, sourceId);
  };
  tree.crossings = {
    'B~2': {
      tree: 'B~2', tree_id: 'tid-s2', title: 'Crossing subtree',
      stations: ['c1', 'c2', 'c3'].map((id, i) => ({ coord_id: `x${i + 1}`, target_coord_ids: [id] })),
      lines: [
        { kind: 'connection', connection_id: 'cross-1', from: 'B/1', to: 'B/2',
          from_coord: 'B~2/1', to_coord: 'B~2/2', from_coord_id: 'x1', to_coord_id: 'x2', direction: 'directed' },
        { kind: 'connection', connection_id: 'cross-2', from: 'B/2', to: 'B/1|a',
          from_coord: 'B~2/2', to_coord: 'B~2/3', from_coord_id: 'x2', to_coord_id: 'x3', direction: 'directed' },
      ],
    },
  };
  state.crossSourceTreeId = 'tid-s1';
  state.crossEdges = false;
  page.renderStage();
  dom.nextFrame();
  checks['the hidden source selection does not filter focus crossings'] = source.hidden && !toggle.hidden
    && state.crossSourceTreeId === 'tid-s1' && calls.at(-1)?.[4] === null
    && element('#edges').querySelectorAll('.e-cross.conn').length === 1;
  const hovered = page.mapProbe.els.get('c2');
  hovered.emit('pointerenter');
  dom.nextFrame();
  checks['the hidden source selection does not filter hover crossings'] = calls.at(-1)?.[4] === null
    && element('#edges').querySelectorAll('.e-cross.conn').length === 2;
  hovered.emit('pointerleave');
  dom.nextFrame();
  state.crossEdges = true;
  page.renderStage();
  dom.nextFrame();
  checks['the visible chooser filters the full overlay by its selected tree'] = !source.hidden && !toggle.hidden
    && calls.at(-1)?.[4] === 'tid-s1' && !element('#edges').querySelector('.e-cross.conn');

  const projection = tree.crossings['B~2'];
  const prepared = page.prepareTree({ ...tree, crossings: { 'B~2': {
    ...projection,
    stations: [1, 2].map((i) => ({ coord_id: `x${i}`, coord: `B~2/${i}`, address: 'B/1', target_coord_ids: ['c1'] })),
    exits_by_coord: { x1: 1, x2: 2 },
  } } });
  page.setMapTree(prepared);
  state.routeHash = page.location.hash;
  const focus = state.outline.card.get('c1');
  const index = prepared.crossIndex;
  // Leave only the prepared index available to the reader and its picker.
  delete state.tree.crossings;
  const exits = page.crossingExits(focus);
  checks['the focused coordinate reads its exit count and station IDs from the prepared index'] =
    exits === index.exitsByTarget.get('c1') && exits.length === 1 && exits[0].n === 3
    && exits[0].stations.join() === 'x1,x2';
  const anchor = element('#cross-source');
  page.jumpToCrossing(anchor, exits[0], focus);
  checks['the crossing picker uses the indexed stations and opens the chosen occurrence'] =
    picker?.anchor === anchor && picker.label === 'Choose a station in B~2'
    && picker.choices.map((choice) => choice.label).join() === 'B~2/1,B~2/2'
    && index.stationsById.get('x2')?.coord === picker.choices[1].label;
  picker?.choices[1]?.run();
  checks['a crossing choice opens its station bookmark'] = page.location.hash === '#/place/x2';
  return checks;
})()"#);
}

#[test]
fn pending_span_hover_and_origin_stripe_stay_consistent() {
    check_frontend(r#"(() => {
  const checks = { 'a pending subtree tab has its own CSS rule': sources.css.includes('.subtree-tab.pending-target') };
  const dom = mapPage();
  const { page, element } = dom;
  const { state, map, mapProbe: probe, camera, showPending, pointerLoads } = page;
  const rows = mapBookRows().map((row) => row.coord_id === 'c3' ? { ...row, coord_id: 'u2' } : row);
  mapTree(page, rows);
  attachMapSubtree(state);
  mapFocus(state, 'c1');
  page.renderStage();
  dom.nextFrame();
  const repeated = state.outline.card.get('u2');
  checks['an ordinary repeated coordinate carries the count and renders a ×2 badge'] =
    !repeated?.station && repeated?.coordinate.repeatCount === 2
    && probe.els.get('u2')?.querySelector('.badge.coordinate-repeat')?.textContent === '×2';
  const marked = (selector) => element('#nodes').querySelectorAll(selector).map((node) => node.dataset.coordId).sort();
  const pending = () => marked('.node.pending-target');
  const begin = (target) => { state.navigation = { pending: true, pendingTarget: null }; showPending(target, pointerLoads.begin()); };
  const clear = () => { state.navigation.pending = false; showPending(null); };

  let scanned = 0;
  const iteration = ['values', 'entries', 'keys', 'forEach', Symbol.iterator];
  for (const method of iteration) {
    const original = probe.els[method];
    probe.els[method] = function (...args) { scanned++; return original.apply(this, args); };
  }
  const beforeQuickRead = dom.queries.length;
  begin('place:u2');
  dom.advance(299);
  const fastWasUnmarked = pending().length === 0;
  clear();
  dom.advance(1);
  checks['a fast navigation clears without walking the Map elements'] = fastWasUnmarked
    && pending().length === 0 && scanned === 0 && !dom.queries.slice(beforeQuickRead).includes('#nodes .node');
  for (const method of iteration) delete probe.els[method];
  begin('place:u2');
  dom.advance(299);
  const early = pending().length === 0;
  dom.advance(1);
  const station = element('#nodes').querySelector('[data-coord-id="u2"]');
  checks['after 300 ms exactly the requested occurrence is pending'] = early && pending().join() === 'u2'
    && station?.classList.contains('pending-target');
  clear();
  checks['the occurrence mark clears when navigation finishes'] = pending().length === 0;

  const switcher = element('#subtree-switcher');
  const currentTab = () => switcher.querySelector('.subtree-tab[aria-current="location"]');
  const bookWasCurrent = !!currentTab()?.classList.contains('book');
  begin('B~1');
  dom.advance(299);
  const tabWasUnmarked = !switcher.querySelector('.subtree-tab.pending-target');
  dom.advance(1);
  const subtree = switcher.querySelector('.subtree-tab[data-tree-id="tid-s1"]');
  const committed = currentTab();
  checks['pending navigation marks its tab while the committed location stays current'] = tabWasUnmarked
    && !!subtree?.classList.contains('pending-target') && !subtree.getAttribute('aria-current')
    && bookWasCurrent && !!committed?.classList.contains('book') && !committed.classList.contains('pending-target');
  clear();
  checks['the pending tab clears on completion'] = !switcher.querySelector('.subtree-tab.pending-target');

  const spanRows = mapBookRows();
  mapTree(page, spanRows);
  mapFocus(state, 'c1');
  map.render();
  dom.nextFrame();
  const span = () => marked('.node.in-span').join();
  const spanCleared = () => !page.spanState()?.from && !span();
  page.markSpan('B/2');
  const mark = page.spanState();
  checks['the span stores host, revision and filing occurrences'] = mark?.treeId === 'tid-b' && mark.revision === 7
    && mark.from === 'B/1' && mark.through === 'B/2' && [...(mark.coordIds || [])].sort().join() === 'c1,c2';
  const painted = span() === 'c1,c2';
  const previousMount = probe.els.get('c3');
  const originalCamera = { ...camera.map };
  camera.map.y = -10000;
  probe.cull();
  Object.assign(camera.map, originalCamera);
  probe.cull();
  const remounted = probe.els.has('c3') && probe.els.get('c3') !== previousMount;
  const synced = span() === 'c1,c2';
  page.paintSpan();
  checks['paint and cull agree on the rebuilt span and exclude the repeated mount'] = painted && remounted && synced && span() === 'c1,c2';
  mapTree(page, spanRows, { archive_revision: 8 });
  mapFocus(state, 'c1');
  map.render();
  dom.nextFrame();
  checks['the span clears when the archive revision changes'] = spanCleared();
  page.markSpan('B/2');
  mapTree(page, mapBookRows('D'), { tree: 'D', tree_id: 'tid-d', root: 'D', archive_revision: 8 });
  mapFocus(state, 'c1');
  map.render();
  dom.nextFrame();
  checks['the span clears when the host changes at the same revision'] = spanCleared();

  const stationDom = mapPage();
  const stationPage = stationDom.page;
  const stationProbe = stationPage.mapProbe;
  const connectionRows = [
    mapCoordinate('r', 'B~1/0', null, 'root'),
    mapCoordinate('a', 'B~1/1', 'r', 'direct'),
    mapCoordinate('b', 'B~1/2', 'a', 'direct', { home_address: 'Other/2', home_tree_key: 'Other',
      home_tree_id: 'tid-other', home_role: 'literature', is_filing: false, origin: 'mount' }),
    mapCoordinate('c', 'B~1/3', 'b', 'direct'),
    mapCoordinate('d', 'B~1/4', 'c', 'direct'),
    mapCoordinate('side', 'B~1/1|a', 'a', 'side', { slot: 1 }),
  ];
  const edge = (connection_id, from, to, direction) => ({ connection_id, direction,
    from_coord_id: from, to_coord_id: to, from: { coord_id: from }, to: { coord_id: to } });
  const conn = mapTree(stationPage, connectionRows, { tree: 'B~1', tree_id: 'tid-s1', role: 'connection', kind: 'connection' }, [
    edge('first', 'a', 'd', 'directed'), edge('parallel', 'd', 'a', 'neutral'), edge('hover', 'b', 'c', 'directed'),
  ]);
  const connState = stationPage.state;
  mapFocus(connState, 'a');
  connState.conn = { tree: conn, focusCard: connState.card };
  stationPage.map.render();
  stationDom.nextFrame();
  const foreign = stationProbe.els.get('b');
  const layoutNode = stationProbe.snapshot().view.index.get('b');
  const card = connState.outline.card.get('b');
  const stripe = foreign.querySelector('.zt-origin-stripe');
  const face = [...foreign.children];
  const sameFace = () => foreign.children.length === face.length
    && face.every((child, i) => foreign.children[i] === child)
    && foreign.querySelector('.zt-origin-stripe') === stripe;
  const redraw = (extra = {}) => {
    const sig = foreign.dataset.sig;
    stationProbe.content(foreign, card, { ...layoutNode, ...extra }, connState.outline);
    return foreign.dataset.sig !== sig;
  };
  const flat = !!stripe && foreign.style['--zt-origin-color'] === 'var(--tree-ink)'
    && sources.css.includes('.node.station:not(:is(.focus, .type-hub, .in, .out)) > .zt-origin-stripe { display: none; }');
  connState.linkedIn.add('b');
  const entering = !redraw() && foreign.classList.contains('in') && sameFace();
  connState.linkedIn.delete('b');
  connState.linkedOut.add('b');
  const outgoing = !redraw() && !foreign.classList.contains('in') && foreign.classList.contains('out') && sameFace();
  connState.linkedOut.delete('b');
  const unlinked = !redraw() && !foreign.classList.contains('out') && sameFace();
  const focused = redraw({ lod: 'focus', role: 'focus' }) && foreign.classList.contains('focus') && !!foreign.querySelector('.zt-origin-stripe');
  const unfocused = redraw() && !foreign.classList.contains('focus') && !!foreign.querySelector('.zt-origin-stripe');
  checks['CSS follows the highlight classes while the station face and stripe stay attached at the same LOD'] = flat
    && entering && outgoing && unlinked && focused && unfocused;

  const indexed = [];
  for (const name of ['directOf', 'sidesOf']) {
    const index = connState.outline[name];
    const get = index.get.bind(index);
    index.get = (id) => { indexed.push([name, id]); return get(id); };
  }
  const structural = stationProbe.structural('a');
  checks['structural neighbors are read from the Direct and Side indexes'] = structural.has('b') && structural.has('side')
    && !structural.has('d') && ['directOf', 'sidesOf'].every((name) => indexed.some(([map, id]) => map === name && id === 'a'));
  const arcs = () => stationDom.element('#edges').querySelectorAll('.e-cross.conn');
  const incident = [];
  const edges = connState.outline.incidentEdges;
  const getEdges = edges.get.bind(edges);
  edges.get = (id) => { incident.push(id); return getEdges(id); };
  stationPage.map.repaintCrossings();
  checks['Connection arcs come from the focused occurrence and keep parallel assertions'] = incident.includes('a') && arcs().length === 2;

  incident.length = 0;
  const beforeHover = stationDom.frames.size;
  foreign.emit('pointerenter');
  foreign.emit('pointerleave');
  foreign.emit('pointerenter');
  const deferred = incident.length === 0 && arcs().length === 2 && stationDom.frames.size === beforeHover + 1;
  stationDom.nextFrame();
  checks['pointer events coalesce painting and show the incident edge at the hovered occurrence'] = deferred
    && incident.filter((id) => id === 'b').length === 1 && arcs().length === 3;
  stationPage.camera.map.y = -10000;
  stationProbe.cull();
  checks['culling the hovered element clears the hover and its arcs'] = !stationProbe.els.has('b')
    && stationProbe.snapshot().hovered == null && arcs().length === 0;
  return checks;
})()"#);
}

#[test]
fn m3_neighbor_clicks_keep_unchanged_faces_and_remove_prior_leaving_nodes() {
    check_frontend(r#"await (async () => {
  const rows = mapBookRows().filter((row) => row.coord_id !== 'c3');
  rows.push(mapCoordinate('c3', 'B/3', 'c2', 'direct'), mapCoordinate('c4', 'B/4', 'c3', 'direct'),
    mapCoordinate('c5', 'B/5', 'c4', 'direct'), mapCoordinate('side', 'B/1|a', 'c1', 'side', { slot: 1 }));
  const book = integrationTree('B', 7, rows, { content_revision: 7, crossings: {} });
  book.cards.find((card) => card.address === 'B/4').links = ['B/1'];
  book.cards.find((card) => card.address === 'B/2').links = ['B/4', 'B/5'];
  const facePaints = new Map();
  const dom = integrationPage(({ endpoint, query }) => {
    if (endpoint === 'tree') return frontendResponse(book);
    if (endpoint === 'card') {
      const at = query.get('at');
      const summary = book.cards.find((card) => card.address === at);
      return frontendResponse(integrationCard(at, 'B', 7, {
        content_revision: 7, card_id: summary.card_id,
        outbound: summary.links.map((address) => ({ address })),
        inbound_near: at === 'B/1' ? ['B/4'] : [],
      }));
    }
    throw new Error('Unexpected Map request: ' + endpoint);
  }, {
    globals: { recordFacePaint: (el) => facePaints.set(el, (facePaints.get(el) ?? 0) + 1) },
    setup: `
      renderStage = () => map.render();
      const paint = applyCardAppearance;
      applyCardAppearance = (el, ...args) => { recordFacePaint(el); return paint(el, ...args); };
    `,
  });
  const { page } = dom;
  const { state, mapProbe: probe, ZtLayout: L, CONN } = page;
  let outlines = 0, indexes = 0, candidates = 0;
  const coordinateOutline = L.coordinateOutline;
  const crossingIndex = CONN.crossingIndex, crossingCandidates = CONN.crossingCandidates;
  L.coordinateOutline = (...args) => { outlines++; return coordinateOutline(...args); };
  CONN.crossingIndex = (...args) => { indexes++; return crossingIndex(...args); };
  CONN.crossingCandidates = (...args) => { candidates++; return crossingCandidates(...args); };
  state.crossEdges = true;
  dom.catalog({ ...integrationOverview(7, book), content_revision: 7 });
  await dom.go('#/card/B%2F1');
  const prepared = state.prepared;
  const side = probe.els.get('side');
  const incoming = probe.els.get('c4'), context = probe.els.get('c5');
  assert.ok(side && incoming && context && outlines === 1 && indexes === 1);
  assert.ok(incoming.classList.contains('in') && context.classList.contains('role-context'));
  const watched = [...probe.els].map(([id, el]) => {
    const { lod, folded } = probe.snapshot().view.index.get(id);
    const children = [...el.children];
    const replace = el.replaceChildren.bind(el);
    const entry = { id, el, lod, folded, children, rebuilds: 0, paints: facePaints.get(el) };
    el.replaceChildren = (...args) => { entry.rebuilds++; return replace(...args); };
    return entry;
  });
  probe.els.get('c2').emit('click');
  assert.equal(dom.location.hash, '#/card/B%2F2');
  await page.route();
  assert.equal(probe.snapshot().view.focus, 'c2');
  const stable = watched.filter(({ id, el, lod, folded }) => {
    const n = probe.snapshot().view.index.get(id);
    return probe.els.get(id) === el && n?.lod === lod && n.folded === folded;
  });
  const facePreserved = stable.some(({ el }) => el === incoming) && stable.some(({ el }) => el === context)
    && stable.every(({ el, children, rebuilds, paints }) => rebuilds === 0 && facePaints.get(el) === paints
      && children.length === el.children.length
      && children.every((child, i) => child === el.children[i]));
  const classesChanged = !incoming.classList.contains('in') && incoming.classList.contains('out')
    && context.classList.contains('out') && context.classList.contains('role-linked');
  const leaving = side.classList.contains('leaving') && side.isConnected;
  const beforeFrame = candidates;
  assert.ok(probe.snapshot().gliding);
  dom.nextFrame(16);
  const geometryOnly = candidates === beforeFrame;

  probe.els.get('c1').emit('click');
  assert.equal(dom.location.hash, '#/card/B%2F1');
  await page.route();
  const cleared = !side.isConnected && probe.els.get('side')?.isConnected;
  const beforeCull = candidates;
  dom.nextFrame(370);
  return {
    'neighbor clicks apply Link and role classes without rebuilding unchanged faces': facePreserved && classesChanged,
    'both clicks reuse the prepared Literature outline and crossing index': outlines === 1 && indexes === 1
      && state.prepared.outline === prepared.outline && state.prepared.crossIndex === prepared.crossIndex,
    'the next click removes the previous leaving face before its timer': leaving && !!cleared,
    'the glide selects crossings only at preparation and on the final cull': geometryOnly && candidates === beforeCull + 1,
  };
})()"#);
}

#[test]
fn m3_crossing_candidates_keep_full_projection_order_lanes_and_endpoints() {
    check_frontend(r#"(() => {
  const dom = mapPage({ bindings: ', prepareTree, setMapTree' });
  const { page } = dom;
  const { state, map, mapProbe: probe, CONN, ZtLayout: L } = page;
  const rows = [...mapBookRows().map((row) => row.coord_id === 'c3' ? { ...row, coord: 'B/2|a', parent_coord_id: 'c2' } : row),
    mapCoordinate('c4', 'B/3', 'c2', 'direct'), mapCoordinate('c5', 'B/4', 'c4', 'direct')];
  const station = (coord_id, ...target_coord_ids) => ({ coord_id, target_coord_ids });
  const line = (connection_id, from_coord_id, to_coord_id, from, to) => ({
    kind: 'connection', connection_id, from_coord_id, to_coord_id, from, to, direction: 'directed',
    from_coord: `B~1/${from_coord_id}`, to_coord: `B~1/${to_coord_id}`,
  });
  const crossings = {
    'B~1': { tree_id: 'tid-s1', stations: [station('s1', 'c1', 'c3'), station('s2', 'c2'),
      station('s3', 'c3'), station('s4', 'c3'), station('s5', 'c4'), station('s6', 'c5')], exits_by_coord: { s1: 2 },
      lines: [line('pair', 's1', 's2', 'B/1', 'B/2'), line('parallel', 's2', 's1', 'B/2', 'B/1'),
        line('loop', 's3', 's4', 'B/2|a', 'B/2|a'), line('offscreen', 's5', 's6', 'B/3', 'B/4')] },
    'B~2': { tree_id: 'tid-s2', stations: [station('t1', 'c1', 'c3'), station('t2', 'c2')],
      lines: [line('third lane', 't1', 't2', 'B/1', 'B/2'), line('legacy paths', 't3', 't4', 'B/2|a', 'B/3')] },
  };
  const entry = page.prepareTree(integrationTree('B', 7, rows, { crossings }));
  page.setMapTree(entry);
  mapFocus(state, 'c2');
  state.crossEdges = true;
  map.render();
  assert.ok(['c1', 'c2', 'c3', 'c4', 'c5'].every((id) => probe.els.has(id)));
  assert.equal(CONN.exitsAt(entry.crossIndex, 'c3')[0].stations.join(), 's1');
  assert.equal(CONN.exitsAt(entry.crossIndex, 'c3')[0].n, 2);

  const fullScan = CONN.visibleCrossings;
  let scanCalls = 0;
  CONN.visibleCrossings = (...args) => { scanCalls++; return fullScan(...args); };
  const snapshot = () => Array.from(probe.edges().filter((edge) => edge.key.startsWith('x')),
    ({ key, from, to, lane, path }) => [key, from, to, lane, path.getAttribute('d')]);
  const oracle = (source) => {
    const { view, drawn, hovered } = probe.snapshot();
    const resolve = (ids, path, id) => ids.length ? ids : [entry.byCoord.get(path) ?? path, id];
    const choose = (ids, skip) => [view.focus, hovered, ...ids]
      .find((id) => id !== skip && ids.includes(id) && drawn.has(id));
    return Array.from(fullScan(entry.crossIndex, view.focus, hovered, true, source)).flatMap((line) => {
      const starts = resolve(line.fromTargets, line.from, line.fromId);
      const ends = resolve(line.toTargets, line.to, line.toId);
      let from = choose(starts);
      const to = choose(ends, from) || choose(ends);
      if (from === to) from = choose(starts, to) || from;
      if (!(drawn.has(from) && drawn.has(to) && (probe.els.has(from) || probe.els.has(to)))) return [];
      const a = drawn.get(from), b = drawn.get(to), loop = from === to;
      const lane = 40 + 14 * line.lane;
      return [[line.key, from, to, lane, L.linkArc(loop ? { ...a, y: a.y - 5 } : a, loop ? { ...b, y: b.y + 5 } : b, lane)]];
    });
  };
  probe.els.get('c3').emit('pointerenter');
  dom.nextFrame();
  // Keep two endpoints in the lens geometry but outside the drawn set.
  for (const id of ['c4', 'c5']) probe.els.delete(id);
  for (const source of [null, 'tid-s1', 'tid-s2', 'missing']) {
    state.crossSourceTreeId = source;
    map.repaintCrossings();
    assert.deepEqual(snapshot(), oracle(source));
    if (source === null) {
      const edges = snapshot();
      assert.equal(edges.length, 5);
      assert.ok(edges.some(([key, from, to]) => key.includes('pair') && from === 'c3' && to === 'c2'));
      assert.ok(edges.some(([key, from, to]) => key.includes('loop') && from === 'c3' && to === 'c3'));
      assert.ok(edges.some(([key, , , lane]) => key.includes('third lane') && lane === 68));
    }
  }
  return { 'the drawn-endpoint overlay matches the full scan without calling it': scanCalls === 0 };
})()"#);
}

#[test]
fn m3_slim_tree_bindings_render_safe_seal_clones_and_invalidate_svg_updates() {
    check_frontend(r#"await (async () => {
  let parses = 0;
  const parsed = (tagName, attrs, children = []) => ({
    tagName, namespaceURI: null, nodeType: 1, children, childNodes: children,
    attributes: Object.entries(attrs).map(([name, value]) => ({ name, value, namespaceURI: null })),
    getAttribute: (name) => attrs[name] ?? null, hasAttribute: (name) => Object.hasOwn(attrs, name),
  });
  class DOMParser {
    parseFromString(markup, type) {
      assert.equal(type, 'image/svg+xml');
      parses++;
      const circle = parsed('circle', { cx: '12', cy: '12', r: markup.match(/r="(\d+)"/)[1] });
      return { documentElement: parsed('svg', { viewBox: '0 0 24 24' }, [circle]) };
    }
  }
  const icon = (r) => `<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="${r}"/></svg>`;
  const star = { style_id: 'star', name: 'Star', svg: icon(6) };
  const book = integrationTree('B', 7, mapBookRows(), { content_revision: 6,
    homes: { 'tid-B': { key: 'B', role: 'literature', hue: 165, can_style_tree: true } } });
  const overview = { ...integrationOverview(7, { ...book }), content_revision: 6,
    appearance_writes: 1, styles: { star } };
  const dom = integrationPage(({ endpoint, query }) => {
    switch (endpoint) {
      case 'tree': return frontendResponse(book);
      case 'card': return frontendResponse(integrationCard('B/1', 'B', 7, { content_revision: 6, card_id: 'c1' }));
      case 'connection': return frontendResponse({ archive_revision: 7, content_revision: 6, trees: [] });
      case 'spreads': return frontendResponse(null);
      case 'styles':
        assert.equal(query.get('bindings'), '1');
        return frontendResponse({ styles: { star }, card_styles: { c1: ['star'], c2: ['star'] }, tree_styles: {},
          archive_revision: 7, content_revision: 6, appearance_writes: 1 });
      default: throw new Error('Unexpected seal request: ' + endpoint);
    }
  }, { globals: { DOMParser }, bindings: ', commitAppearance, sealTemplates', setup: 'renderStage = () => map.render();' });
  const { page } = dom;
  await page.refresh(overview);
  await dom.go('#/card/B%2F1');
  const cards = ['c1', 'c2'].map((id) => page.mapProbe.els.get(id));
  assert.ok(cards.every(Boolean));
  const seals = () => cards.map((face) => face.querySelector('.zt-card-seal')?.firstChild);
  const [first, second] = seals();
  const template = page.sealTemplates.get('star')?.node;
  const cloned = parses === 1 && first !== second && [first, second].every((svg) => svg && svg !== template
    && svg.firstChild.getAttribute('r') === '6');
  await page.commitAppearance('style', { style: { ...star, svg: icon(9) }, archive_revision: 8,
    content_revision: 6, appearance_writes: 2 });
  const updated = parses === 2 && page.sealTemplates.get('star')?.node !== template
    && seals().every((svg) => svg?.firstChild.getAttribute('r') === '9');
  await page.commitAppearance('delete', { style_id: 'star', archive_revision: 9, content_revision: 6, appearance_writes: 3 });
  return {
    'a live slim tree hydrates its sparse bindings during refresh': dom.requests.filter((req) => req.path === '/api/styles?bindings=1').length === 1,
    'the same safe icon is parsed once and cloned for each face': cloned,
    'changing the definition reparses once and updates both faces': updated,
    'deleting the definition releases its SVG template': !page.sealTemplates.has('star') && seals().every((svg) => !svg),
  };
})()"#);
}

#[test]
fn m3_repeated_foreign_mount_uses_the_host_inbound_index_past_reader_cap() {
    check_frontend(r#"(() => {
  const dom = mapPage({ bindings: ', prepareTree, setMapTree' });
  const { page, element } = dom;
  const { state, map, mapProbe: probe } = page;
  const home = 'Other/1';
  const mount = { card_id: 'shared', home_address: home, home_tree_id: 'tid-other',
    is_filing: false, origin: 'mount', places: 3 };
  const rows = mapBookRows().map((row) => ['c1', 'c3'].includes(row.coord_id) ? { ...row, ...mount } : row);
  rows.push(mapCoordinate('local', 'B/3', 'c2', 'direct', { home_tree_id: 'tid-B' }));
  const book = integrationTree('B', 7, rows, { can_edit_coordinate: true,
    homes: { 'tid-B': { key: 'B', role: 'literature', hue: 165, can_style_tree: true },
      'tid-other': { key: 'Other', role: 'literature', hue: 225, can_style_tree: false } },
    coordinate_cards: { [home]: { address: home, card_id: 'shared', home_tree_id: 'tid-other', title: 'Repeated mount' } },
  });
  Object.assign(book.cards.find((card) => card.address === 'B/3'), {
    links: [home], term_use_targets: [home], ordinary_and_term: [home],
  });
  const entry = page.prepareTree(book);
  page.setMapTree(entry);
  const reverse = [...Array.from({ length: 50 }, (_, i) => ({ address: `Elsewhere/${i + 1}` })), { address: 'B/3' }];
  state.card = integrationCard(home, 'Other', 7, { card_id: 'shared', inbound: reverse.slice(0, 50), inbound_near: null });
  state.activeCoordId = 'c3';
  state.termEdges = true;
  map.render();
  const local = probe.els.get('local');
  return {
    'slim foreign summaries and occurrences take their own Home metadata':
      book.coordinate_cards[home].home_tree_key === 'Other' && book.coordinate_cards[home].links.length === 0
      && entry.byCoordId.get('c3').home_hue === 225 && entry.byCoordId.get('c3').can_style_tree === false
      && entry.byCoordId.get('c3').can_edit_coordinate === true,
    'the Map discovers the 51st reverse link and retargets its ordinary and Term arcs to the repeated mount':
      !!local?.classList.contains('in') && entry.byHome.get(home) === 'c1' && [...entry.localInbound.get(home)].join() === 'local'
      && probe.edges().filter(({ from, to }) => from === 'local' && to === 'c3').length === 2
      && element('#edges').querySelectorAll('.e-link.in, .e-term.in').length === 2,
  };
})()"#);
}

#[test]
fn m5_api_propagates_abort_error_during_json_decode() {
    check_frontend(r#"await (async () => {
  const controller = new AbortController();
  const aborted = new DOMException('Body read aborted', 'AbortError');
  const { api } = loadApp('api', {
    fetch: async (_path, { signal }) => ({
      ok: true, status: 200,
      json: async () => {
        if (!signal) throw new SyntaxError('Malformed JSON');
        controller.abort(aborted);
        throw signal.reason;
      },
    }),
  });
  const path = 'card?at=B%2F1&places=1';
  return {
    'api preserves an AbortError from JSON decoding':
      await api(path, undefined, controller.signal).then(() => false, (error) => error === aborted),
    'api rejects malformed JSON on HTTP 200': await api(path).then(() => false, () => true),
  };
})()"#);
}

#[test]
fn m5_reader_renders_immediately_without_waiting_for_tree_map() {
    check_frontend(r#"await (async () => {
  const book = integrationTree('B', 1, mapBookRows(), { reset_gen: 0, tree_rev: 1 });
  const filing = { ...book.coordinates[1], tree: book.tree, tree_id: book.tree_id,
    tree_role: book.role, host_tree_rev: book.tree_rev };
  const at = filing.home_address, hash = '#/card/' + encodeURIComponent(at);
  const title = 'Card from the fast read';
  const card = integrationCard(at, book.tree, book.archive_revision, {
    card_id: filing.card_id, kind: 'regular', context: 'regular', title, body: '',
    reset_gen: book.reset_gen, places: [filing],
  });
  const cardReply = deferredResponse(), treeReply = deferredResponse();
  const dom = integrationPage(({ endpoint }) => {
    if (endpoint === 'card') return cardReply.promise;
    if (endpoint === 'tree') return treeReply.promise;
    throw new Error('Unexpected navigation request: ' + endpoint);
  }, {
    globals: {
      ZtLock: { activeLock: () => null, refusalText: () => null, writeGate: () => ({ allowed: true }), cardState: () => null },
    },
    setup: `
      paintReader = renderReader;
      wireMarkdown = paintDistant = requestDistant = () => {};
    `,
  });
  dom.catalog({ ...integrationOverview(book.archive_revision, book), reset_gen: book.reset_gen });
  const { state } = dom.page;
  const reader = dom.element('#reader');
  const showsTitle = () => reader.querySelector('h1.title')?.children.includes(title) === true;
  const navigation = dom.go(hash);
  await new Promise(setImmediate);
  const requested = (path) => dom.requests.some((request) => request.path === path);
  const parallelReads = requested('/api/card?at=' + encodeURIComponent(at) + '&places=1')
    && requested('/api/tree?id=' + book.tree);

  cardReply.resolve(frontendResponse(card));
  // Drain the Card continuation while the Tree response is still held.
  await new Promise(setImmediate);
  const earlyCommit = state.card?.address === at && state.routeHash === hash;
  const earlyRender = showsTitle();

  treeReply.resolve(frontendResponse(book));
  await navigation;
  await new Promise(setImmediate);
  return {
    'the Card with Places and speculative Tree requests overlap': parallelReads,
    'the Reader commits the Card while the Map Tree is pending': earlyCommit,
    'the Reader renders the Card title while the Map Tree is pending': earlyRender,
    'the late Tree attaches its outline and keeps the selected Card visible': state.tree?.tree_id === book.tree_id
      && state.outline?.card.has(filing.coord_id) && state.card?.address === at && showsTitle()
      && dom.element('#toasts').children.length === 0,
  };
})()"#);
}

#[test]
fn p0_06_failed_deferred_map_clears_station_pending() {
    check_frontend(r#"await (async () => {
  const book = integrationTree('B', 1, mapBookRows());
  const filing = m6Place(book, book.coordinates[1]);
  const mount = connectionStation('mount', 'B~1/1', 'root-B~1', 'direct', {
    home_address: filing.home_address, card_id: filing.card_id, is_filing: false, can_edit_card: true,
  });
  const host = m6ConnectionTree('B~1', book, 1, 'human', [mount]);
  const card = integrationCard(filing.home_address, book.tree, 1, {
    card_id: filing.card_id, kind: 'regular', context: 'regular', title: 'Mounted Card', body: '',
    places: [filing, m6Place(host, mount)],
  });
  const mapReplies = [deferredResponse(), deferredResponse()];
  const warnings = [];
  let attempts = 0;
  const dom = integrationPage(({ endpoint, query }) => {
    if (endpoint === 'resolve') return frontendResponse({
      exists: true, coord_id: mount.coord_id, card_id: mount.card_id, status: 'live', address: mount.home_address,
      host_tree: host.tree, host_tree_id: host.tree_id, host_role: host.role, archive_revision: 1,
    });
    if (endpoint === 'card') return frontendResponse(card);
    if (endpoint === 'tree') {
      assert.equal(query.get('id'), host.tree);
      assert.equal(query.get('view'), 'stations');
      return mapReplies[attempts++].promise;
    }
    throw new Error('Unexpected navigation request: ' + endpoint);
  }, {
    bindings: ', actionSubject, available',
    globals: {
      console: { warn: (...args) => warnings.push(args) },
      ZtLock: { activeLock: () => null, refusalText: () => null, writeGate: () => ({ allowed: true }), cardState: () => null },
    },
    setup: `
      paintReader = renderReader;
      wireMarkdown = paintDistant = requestDistant = () => {};
    `,
  });
  dom.catalog(integrationOverview(1, book, host));
  const { state, actionSubject, available, CONN } = dom.page;
  const reader = dom.element('#reader');
  const showsCard = () => reader.querySelector('h1.title')?.children.includes(card.title);
  const editButton = () => reader.querySelectorAll('button').find((button) => button.children.includes('Edit'));
  const hash = CONN.stationHash(mount.coord_id);
  const navigation = dom.go(hash);
  await new Promise(setImmediate);
  const renderedCard = state.card, body = reader.querySelector('.md');
  const waitedWithCard = attempts === 1 && state.stationPending === true && showsCard() && editButton()?.hasAttribute('disabled');
  mapReplies[0].resolve(frontendResponse({ error: 'Unavailable' }, 503));
  await new Promise(setImmediate);
  const retriedWithCard = attempts === 2 && state.stationPending === true && showsCard();
  mapReplies[1].resolve(frontendResponse({ error: 'Still unavailable' }, 503));
  await navigation;
  return {
    'the Reader shows the Card during the speculative read and the single retry': waitedWithCard && retriedWithCard,
    'both 503s leave the same Reader Card and body visible and clear the pending flag':
      attempts === 2 && state.stationPending === false && state.card === renderedCard && showsCard()
      && !!body && reader.querySelector('.md') === body && state.routeHash === hash,
    'Card actions resume at the selected coordinate and the Map failure is reported without an error toast':
      actionSubject().station?.coord_id === mount.coord_id && available('card') && editButton()?.hasAttribute('disabled') === false
      && reader.querySelector('p[role="status"]')?.textContent === 'The Map could not load for this coordinate.'
      && warnings.length === 1 && warnings[0][1].status === 503 && dom.element('#toasts').children.length === 0,
  };
})()"#);
}

#[test]
fn integration_generation_guards_block_late_reads_across_caches_and_refresh() {
    check_frontend(r#"await (async () => {
  const checks = {};
  const book = integrationTree('bk', 1, mapBookRows('bk'));
  const overview = { ...integrationOverview(1, book), content_revision: 1, connection_list_writes: 0 };
  const staleOverview = { ...overview, fingerprint: 'held overview', connection_list_writes: 1 };
  const staleListing = { archive_revision: 1, connection_list_writes: 1, trees: [integrationTree('bk~1', 1)] };
  const cardReply = deferredResponse();
  const withPlacesReply = deferredResponse();
  const treeReply = deferredResponse();
  const placesReply = deferredResponse();
  const overviewReply = deferredResponse();
  const listingReply = deferredResponse();
  const supersededNavigation = deferredResponse();
  const secondNavigation = deferredResponse();
  const firstNavigation = deferredResponse();
  let holdListing = false;
  let routing = false;
  let restartAfterWrite = false;
  let revision = 1;
  let cardTitle = 'Current card';
  const dom = integrationPage(({ endpoint, body, query }) => {
    const at = query.get('at');
    switch (endpoint) {
      case 'card':
        if (at === 'bk/1') return (routing ? supersededNavigation : cardReply).promise;
        if (at === 'bk/2' && restartAfterWrite && revision === 1) return firstNavigation.promise;
        if (at === 'bk/2' && routing) return secondNavigation.promise;
        if (at === 'bk/4') return withPlacesReply.promise;
        return frontendResponse(integrationCard(at, 'bk', revision, { title: cardTitle,
          card_id: book.coordinates.find((row) => row.home_address === at)?.card_id ?? at }));
      case 'tree':
        if (query.get('id') === 'bk' && restartAfterWrite) return frontendResponse({ ...book, archive_revision: revision });
        return query.get('id') === 'bk' ? treeReply.promise : frontendResponse(integrationTree('warm', 1));
      case 'places':
        if (query.get('ats') === 'bk/2') return placesReply.promise;
        return frontendResponse({ archive_revision: 1, places: { 'warm/1': [] } });
      case 'overview': return revision === 1 ? overviewReply.promise
        : frontendResponse(integrationOverview(revision, { ...book, archive_revision: revision }));
      case 'connection':
        if (body.tool === 'list_connection_trees') {
          if (revision > 1) return frontendResponse({ trees: [], archive_revision: revision });
          return holdListing ? listingReply.promise : frontendResponse(staleListing);
        }
        assert.equal(body.tool, 'move_coordinate');
        assert.equal(body.args.preview, true);
        return frontendResponse({ applied: false });
      case 'spreads': return frontendResponse(body ? { saved: true } : null);
      case 'ask': return frontendResponse({ spreads: [] });
      case 'delete': return frontendResponse({ confirm: 'del' });
      case 'edit':
        if (restartAfterWrite) revision++;
        return frontendResponse({ address: body.at });
      default: throw new Error('Unexpected request: ' + endpoint);
    }
  }, { bindings: ', actionSubject' });
  const { api, cardAt, readCardWithPlaces, readTree, askPlaces, placesCache, refresh, preparedTrees,
    cardCache, state, spanMark, actionSubject } = dom.page;
  dom.catalog(overview);
  const savedOverview = state.overview;
  const savedListing = { archiveId: null, resetGen: 0, connectionListWrites: 0, trees: [] };
  const savedCard = integrationCard('bk/3', 'bk', 1);
  Object.assign(state, { connListing: savedListing, card: savedCard });
  await readTree('warm', 1);
  await cardAt('bk/3');
  askPlaces('warm/1');
  dom.advance(40);
  await new Promise(setImmediate);
  state.resolvedCache.set('bk/3', savedCard);
  Object.assign(spanMark, { treeId: book.tree_id, revision: 1, from: 'bk/1', through: 'bk/2' });
  spanMark.coordIds.add('c1');

  const oldReads = Promise.allSettled([cardAt('bk/1'), readCardWithPlaces('bk/4', undefined, 1), readTree('bk', 1)]);
  const oldRefresh = Promise.allSettled([refresh()]);
  askPlaces('bk/2');
  dom.advance(40);
  askPlaces('bk/3');
  const requested = (endpoint, at) => dom.requests.some((req) => req.endpoint === endpoint
    && (!at || [req.query.get('at'), req.query.get('id'), req.query.get('ats')].includes(at)));
  assert.ok(requested('card', 'bk/1') && requested('card', 'bk/4') && requested('tree', 'bk')
    && requested('places', 'bk/2') && requested('overview'), 'revision 1 reads are in flight');
  const warmTree = preparedTrees.get('warm');
  const warmCards = [...cardCache.cards];
  const warmPlaces = placesCache.rows.get('warm/1');
  assert.ok(warmTree && warmCards.length && warmPlaces && placesCache.queue.has('bk/3'), 'caches are primed');
  for (const [label, endpoint, body] of [
    ['a Spread save', 'spreads', { current: null, spreads: [] }],
    ['a read POST', 'ask', { question: 'Where is the card?' }],
    ['a preview', 'connection', { tool: 'move_coordinate', args: { preview: true } }],
    ['a confirmation plan', 'delete', { at: 'bk/1' }],
  ]) {
    await api(endpoint, body);
    checks[label + ' preserves the tree, Card, and Places caches'] = preparedTrees.get('warm') === warmTree
      && warmCards.every(([key, card]) => cardCache.cards.get(key) === card)
      && placesCache.rows.get('warm/1') === warmPlaces && placesCache.asked.has('bk/2') && placesCache.queue.has('bk/3');
  }
  const edit = () => api('edit', { at: 'bk/1', text: '# Updated' });
  await edit();
  checks['an acknowledged edit clears cached and queued reads and the marked span immediately'] =
    state.revision === 1 && preparedTrees.size === 0 && cardCache.cards.size === 0
    && placesCache.rows.size === 0 && placesCache.asked.size === 0 && placesCache.queue.size === 0
    && state.resolvedCache.size === 0 && spanMark.from == null && spanMark.coordIds.size === 0;

  cardReply.resolve(frontendResponse(integrationCard('bk/1', 'bk', 1)));
  withPlacesReply.resolve(frontendResponse(integrationCard('bk/4', 'bk', 1)));
  treeReply.resolve(frontendResponse(book));
  placesReply.resolve(frontendResponse({ archive_revision: 1, places: { 'bk/2': [book.coordinates[2]] } }));
  await oldReads;
  await new Promise(setImmediate);
  checks['pre-write Card, Tree, and Places replies cannot refill caches at the same revision'] =
    cardCache.cards.size === 0 && preparedTrees.size === 0 && placesCache.rows.size === 0;
  overviewReply.resolve(frontendResponse(staleOverview));
  await oldRefresh;
  checks['a pre-write overview cannot publish a catalog or change the reader'] =
    state.overview === savedOverview && state.connListing === savedListing && state.card === savedCard;

  // Hold the listing after refresh has accepted the new overview.
  dom.catalog(overview);
  await dom.go('#/card/bk%2F3');
  const currentCard = state.card, currentListing = state.connListing;
  const beforeRefresh = dom.requests.length;
  cardTitle = 'Stale refresh Card';
  holdListing = true;
  const lateRefresh = refresh(staleOverview);
  await new Promise(setImmediate);
  const refreshRequests = dom.requests.slice(beforeRefresh);
  assert.ok(state.overview === staleOverview && refreshRequests.some((req) => req.body?.tool === 'list_connection_trees')
    && !refreshRequests.some((req) => req.endpoint === 'card'),
    'the catalog publishes independently of the listing and keeps the selected Card');
  await edit();
  listingReply.resolve(frontendResponse(staleListing));
  await lateRefresh.catch(() => {});
  checks['a pre-write listing cannot replace the warm listing or the selected Card after the write'] =
    state.overview === staleOverview && state.connListing === currentListing && state.card === currentCard;

  routing = true;
  const reader = dom.element('#reader');
  const superseded = dom.go('#/card/bk%2F1');
  dom.advance(301);
  checks['a held navigation marks the reader pending after 300 ms'] =
    reader.classList.contains('pending') && state.navigation.pendingTarget === 'bk/1';
  await edit();
  const newest = dom.go('#/card/bk%2F2');
  dom.advance(301);
  const navigation = state.navigation;
  const toasts = dom.element('#toasts');
  const toastCount = toasts.children.length;
  supersededNavigation.reject(new Error('late failure from the superseded route'));
  await superseded;
  checks['a superseded failure leaves the newer pending reader and its target alone'] =
    toasts.children.length === toastCount && state.navigation === navigation && navigation.pending
    && navigation.pendingTarget === 'bk/2' && reader.classList.contains('pending');
  secondNavigation.resolve(frontendResponse(integrationCard('bk/2', 'bk', 1, { card_id: 'c2' })));
  await newest;
  checks['the newer route commits and clears its own pending state'] =
    state.card?.address === 'bk/2' && !navigation.pending && !reader.classList.contains('pending');

  routing = false;
  await dom.go('#/card/bk%2F3');
  cardCache.cards.clear();
  restartAfterWrite = true;
  const beforeRestart = dom.requests.length;
  const held = dom.go('#/card/bk%2F2');
  const heldNavigation = state.navigation;
  dom.advance(301);
  assert.ok(dom.requests.slice(beforeRestart).some((req) => req.path === '/api/card?at=bk%2F2&places=1'));
  assert.equal(heldNavigation.pendingTarget, 'bk/2');
  assert.equal(actionSubject().kind, 'pending');
  assert.equal(state.card?.address, 'bk/3');
  cardTitle = 'Card after the edit';
  await edit();
  await refresh();
  assert.equal(state.revision, 2);
  assert.equal(state.navigation, heldNavigation, 'the original route is still held during refresh');
  firstNavigation.resolve(frontendResponse(integrationCard('bk/2', 'bk', 1, { title: 'Before the edit', card_id: 'c2' })));
  await held;
  const navigations = dom.requests.slice(beforeRestart).filter((req) => req.endpoint === 'card' && req.query.get('at') === 'bk/2');
  checks['a write and refresh restart the held route under the new generation'] = navigations.length === 2
    && state.navigation !== heldNavigation && state.card?.address === 'bk/2'
    && state.card.title === 'Card after the edit' && state.card.archive_revision === 2
    && state.routeHash === '#/card/bk%2F2' && state.navigation.pending === false
    && actionSubject().kind !== 'pending' && !reader.classList.contains('pending') && toasts.children.length === toastCount;
  return checks;
})()"#);
}

#[test]
fn integration_refresh_retries_a_map_from_before_the_selected_tree_edit() {
    check_frontend(r#"await (async () => {
  const book = integrationTree('B', 1, mapBookRows(), { tree_rev: 1 });
  const edited = { ...book, archive_revision: 2, tree_rev: 2, title: 'Fresh tree' };
  const overview = integrationOverview(1, book);
  const changed = integrationOverview(2, edited);
  let refreshing = false;
  let mapReads = 0;
  const dom = integrationPage(({ endpoint, body }) => {
    switch (endpoint) {
      case 'tree': return frontendResponse(refreshing && ++mapReads > 1 ? edited : book);
      case 'card': {
        const tree = refreshing ? edited : book;
        return frontendResponse(integrationCard('B/2', 'B', tree.archive_revision, {
          card_id: 'c2', places: [{ ...book.coordinates[2], tree: 'B', tree_id: book.tree_id,
            tree_role: book.role, host_tree_rev: tree.tree_rev }],
        }));
      }
      case 'connection':
        assert.equal(body.tool, 'list_connection_trees');
        return frontendResponse({ trees: [], archive_revision: 2 });
      case 'spreads': return frontendResponse(null);
      default: throw new Error('Unexpected refresh request: ' + endpoint);
    }
  });
  const { state, preparedTrees, refresh } = dom.page;
  dom.catalog(overview);
  await dom.go('#/card/B%2F2');
  const warm = preparedTrees.get('B');
  assert.equal(warm?.rawTree.title, 'Tree B');
  dom.requests.length = 0;
  refreshing = true;
  await refresh(changed);
  const reads = dom.requests.filter((req) => ['overview', 'tree', 'card'].includes(req.endpoint));
  const fresh = preparedTrees.get('B');
  return {
    'refresh rereads the Card once and retries the Map when its tree revision is older':
      reads.map((req) => req.endpoint).join() === 'card,tree,tree',
    'the retry caches the edited tree and attaches it to the reader':
      fresh !== warm && fresh?.rawTree.tree_rev === 2 && fresh.rawTree.title === 'Fresh tree'
      && state.tree?.title === 'Fresh tree' && state.overview?.fingerprint === changed.fingerprint
      && state.card?.address === 'B/2' && state.routeHash === '#/card/B%2F2'
      && state.navigation.pending === false && dom.element('#toasts').children.length === 0,
  };
})()"#);
}

#[test]
fn integration_unified_prepared_trees_and_routes_abc_warm_and_cold() {
    check_frontend(r#"await (async () => {
  const checks = {};
  const own = { home_tree_key: 'B~1', home_tree_id: 'tid-B~1', home_role: 'connection', origin: 'native' };
  const root = connectionStation('s-root', 'B~1/0', null, 'root', { ...own, home_address: 'B~1', card_id: 'B~1' });
  const native = connectionStation('s-nat', 'B~1/3', 's-repeat', 'direct',
    { ...own, home_address: 'B~1#1', card_id: 'B~1#1' });
  const mounted = { home_address: 'B/2', home_tree_key: 'B', home_tree_id: 'tid-B', home_role: 'literature',
    card_id: 'c2', is_filing: false, origin: 'mount', places: 3 };
  const mount = connectionStation('s-mount', 'B~1/1', 's-root', 'direct', mounted);
  const repeat = connectionStation('s-repeat', 'B~1/2', 's-mount', 'direct', mounted);
  const gone = { home_address: 'Gone/1', card_id: 'gone', status: 'missing', is_filing: false, origin: 'mount' };
  const missing = connectionStation('s-miss', 'B~1/4', 's-nat', 'direct', gone);
  const cold = connectionStation('s-cold', 'B~1/5', 's-miss', 'direct', { ...mounted, home_address: 'B/3', card_id: 'B/3' });
  const coldMissing = connectionStation('s-miss-cold', 'B~1/6', 's-cold', 'direct', gone);
  const promoted = mapCoordinate('topic-card', '0/1', 'topic-root', 'direct',
    { tree: '0', tree_id: 'tid-0', tree_role: 'topic', card_id: '0/1' });
  const edge = (connection_id, from_coord_id, to_coord_id) => ({ connection_id, from_coord_id, to_coord_id, direction: 'directed' });
  const edges = [edge('mount-edge', 's-mount', 's-root'), edge('repeat-edge', 's-repeat', 's-nat')];
  const attachment = { attached_tree_id: 'tid-B', attached_to: 'B', subtree_num: 1 };
  const rows = (revision) => [root, mount, repeat, native, ...(revision === 1 ? [] : [missing, cold, coldMissing])];
  const book = (rev) => integrationTree('B', rev, mapBookRows());
  const topic = (rev) => integrationTree('0', rev, [mapCoordinate('topic-root', '0/0', null, 'root'), promoted]);
  const host = (rev) => integrationTree('B~1', rev, rows(rev), {
    ...attachment, tree_rev: rev, root_coord_id: 's-root', mounted: rev === 1 ? 2 : 5, native: 1, connections: edges,
  });
  // The station view sends the flat rows and edge endpoints and leaves the compatibility aliases to the client.
  const projection = (rev) => {
    const { root, cards, kind, fingerprint, mounted, native, coordinates, ...meta } = host(rev);
    return { ...meta, total_coordinates: coordinates.length, coordinates: coordinates.map(({
      tree, tree_id, tree_role, host, host_workspace, ...row
    }) => row) };
  };
  const legacyHost = (rev) => asLegacyConnection({ ...host(rev), connections: edges.map((edge) => ({
    ...edge, from: { coord_id: edge.from_coord_id }, to: { coord_id: edge.to_coord_id },
  })) });
  const cardAtAddress = (at, rev) => {
    if (at === 'B~1#2' || at === '0/1') return integrationCard('0/1', '0', rev, { places: [promoted] });
    const tree = at.startsWith('B~1') ? 'B~1' : 'B';
    const places = [...book(rev).coordinates, ...rows(rev).map((row) => ({ ...row, host_tree_rev: rev }))]
      .filter((row) => row.home_address === at);
    return integrationCard(at, tree, rev, { card_id: places[0]?.card_id ?? at, places });
  };
  let revision = 1;
  let coldTreeReply, coldCardReply;
  const dom = integrationPage(({ endpoint, body, query }) => {
    const at = query.get('at');
    switch (endpoint) {
      case 'tree':
        if (query.get('id') === 'B~1') {
          if (query.get('view') === 'stations') return coldTreeReply?.promise ?? frontendResponse(projection(revision));
          return frontendResponse(host(revision));
        }
        return frontendResponse(query.get('id') === '0' ? topic(revision) : book(revision));
      case 'card':
        if (at === 'B/3' && coldCardReply) return coldCardReply.promise;
        return frontendResponse(cardAtAddress(at, revision));
      case 'resolve': {
        const station = rows(revision).find((row) => at === 'place:' + row.coord_id);
        return frontendResponse(station ? { exists: true, coord_id: station.coord_id, card_id: station.card_id,
          host_tree: 'B~1', host_tree_id: 'tid-B~1', host_role: 'connection', status: station.status,
          address: station.status === 'live' ? station.home_address : null, archive_revision: revision,
        } : { exists: false, address: at, archive_revision: revision });
      }
      case 'connection':
        if (body.tool === 'get_connection_tree') return frontendResponse(legacyHost(revision));
        if (body.tool === 'list_connection_trees') return frontendResponse({
          trees: [host(revision)], archive_revision: revision, connection_list_writes: revision,
        });
        assert.equal(body.tool, 'list_coordinates');
        if (body.args.at?.startsWith('place:')) return frontendResponse({ coordinates: rows(revision), archive_revision: revision });
        {
          const card = cardAtAddress(body.args.at ?? body.args.card_id.replace(/^c2$/, 'B/2'), revision);
          return frontendResponse({ coordinates: card.places, home: card.address, home_role: card.tree === '0' ? 'topic' : 'connection',
            archive_revision: revision });
        }
      case 'spreads': return frontendResponse(null);
      default: throw new Error('Unexpected request: ' + endpoint);
    }
  });
  const { state, preparedTrees, cachedTree, missingNodes, ZtLayout, CONN } = dom.page;
  const builds = [];
  for (const [object, name, label] of [
    [ZtLayout, 'coordinateOutline', 'coordinate'], [ZtLayout, 'outline', 'address'],
    [CONN, 'outline', 'connection'], [CONN, 'mapTree', 'legacy map'],
  ]) {
    const original = object[name];
    object[name] = (...args) => { builds.push(label); return original(...args); };
  }
  const requests = dom.requests;
  const treeLoads = () => requests.filter((req) => req.endpoint === 'tree');
  const cardLoads = () => requests.filter((req) => req.endpoint === 'card');
  const usesTool = (tool) => requests.some((req) => req.body?.tool === tool);
  const reset = () => { requests.length = 0; builds.length = 0; };
  const catalog = () => ({ ...integrationOverview(revision, book(revision), host(revision), topic(revision)),
    connection_list_writes: revision });
  dom.catalog(catalog());
  await dom.go('#/card/B');
  assert.equal(state.card?.address, 'B', 'warm the book through its ordinary route');

  reset();
  await dom.go('#/conn/B~1');
  const entry = preparedTrees.get('B~1');
  const stationTree = state.conn?.tree;
  checks['the cold Connection route uses the station projection and builds one coordinate outline'] =
    treeLoads().map((req) => req.path).join() === '/api/tree?id=B~1&view=stations'
    && !usesTool('get_connection_tree') && builds.join() === 'coordinate' && state.conn?.stationId === 's-root';
  checks['the canonical prepared entry holds the station identity and all coordinate indexes'] =
    entry?.treeId === 'B~1' && entry.treeUuid === 'tid-B~1' && entry.role === 'connection'
    && entry.byCoordId?.get('s-mount')?.card_id === 'c2' && entry.directOf?.has('s-root')
    && typeof entry.sidesOf?.get === 'function' && entry.incidentEdges?.has('s-repeat') && entry.byHome?.has('B/2');
  checks['the connection reader sees aliased station rows and counts'] =
    !!stationTree?.coordinates && stationTree.placements === stationTree.coordinates
    && stationTree.mounted === 2 && stationTree.native === 1;

  reset();
  await dom.go('#/place/s-mount');
  const firstCard = state.card, firstStation = state.conn?.stationId;
  await dom.go('#/place/s-repeat');
  const secondCard = state.card, secondStation = state.conn?.stationId;
  const incident = (id) => entry?.incidentEdges?.get(id)?.map((item) => item.connection_id).join();
  checks['repeated mounts share one fetched Card and keep independent station and edge identities'] =
    firstCard?.address === 'B/2' && secondCard === firstCard && cardLoads().length === 1
    && firstStation === 's-mount' && secondStation === 's-repeat'
    && incident(firstStation) === 'mount-edge' && incident(secondStation) === 'repeat-edge';
  checks['warm station navigation reuses the host and its outline without coordinate lookup'] =
    treeLoads().length === 0 && !usesTool('get_connection_tree') && !usesTool('list_coordinates')
    && !requests.some((req) => req.endpoint === 'resolve') && builds.length === 0;

  await dom.go('#/conn/B~1');
  reset();
  await dom.go('#/card/B');
  const onBook = state.card?.address === 'B' && !state.conn;
  await dom.go('#/conn/B~1');
  checks['warm Connection to book to Connection preserves the prepared entries'] =
    onBook && state.conn?.stationId === 's-root' && preparedTrees.get('B~1') === entry
    && treeLoads().length === 0 && !usesTool('get_connection_tree') && builds.length === 0;
  await dom.go('#/');
  revision = 2;
  await dom.page.refresh(catalog());
  const missed = !cachedTree('B~1', revision);
  reset();
  await dom.go('#/conn/B~1');
  checks['a changed Connection tree revision invalidates its entry even when the filing fingerprint is unchanged'] =
    missed && treeLoads().some((req) => req.path === '/api/tree?id=B~1&view=stations')
    && preparedTrees.get('B~1')?.rawTree.tree_rev === revision;
  reset();
  await dom.go('#/place/s-miss');
  checks['a warm Missing station needs no Card, host, outline, or coordinate lookup'] =
    state.card === null && state.conn?.stationId === 's-miss' && requests.length === 0 && builds.length === 0;

  await dom.go('#/');
  preparedTrees.clear();
  reset();
  coldTreeReply = deferredResponse();
  coldCardReply = deferredResponse();
  const coldRoute = dom.go('#/place/s-cold');
  await new Promise(setImmediate);
  const resolution = requests.findIndex((req) => req.path === '/api/resolve?at=place%3As-cold');
  const treeRequest = requests.findIndex((req) => req.path === '/api/tree?id=B~1&view=stations');
  const cardRequest = requests.findIndex((req) => req.endpoint === 'card' && req.query.get('at') === 'B/3');
  checks['cold live station resolution starts its host and Card reads in parallel'] =
    resolution >= 0 && treeRequest > resolution && cardRequest > resolution && !usesTool('list_coordinates');
  coldTreeReply.resolve(frontendResponse(projection(revision)));
  coldCardReply.resolve(frontendResponse(cardAtAddress('B/3', revision)));
  await coldRoute;
  coldTreeReply = coldCardReply = null;
  checks['the cold live station lands at its own occurrence'] = state.conn?.stationId === 's-cold' && state.card?.address === 'B/3';

  await dom.go('#/');
  preparedTrees.clear();
  reset();
  await dom.go('#/place/s-miss-cold');
  checks['a cold Missing station resolves its host without reading a Card'] =
    requests.some((req) => req.path === '/api/resolve?at=place%3As-miss-cold')
    && treeLoads().some((req) => req.path === '/api/tree?id=B~1&view=stations')
    && !usesTool('list_coordinates') && cardLoads().length === 0
    && state.conn?.stationId === 's-miss-cold' && state.card === null;
  checks['station resolution leaves place keys out of the address caches'] =
    [...state.resolvedCache.keys(), ...missingNodes].every((key) => !key.startsWith('place:'));

  const model = () => ({ address: 'B/5', model: { head: { address: 'B/1' } } });
  const excursion = { id: 's1', label: 'B/1 in B~1' };
  const handleRead = (handle) => cardLoads().map((req) => req.path).join() === '/api/card?at=' + encodeURIComponent(handle) + '&places=1';
  reset();
  Object.assign(state, { card: model(), excursion });
  await dom.go('#/card/B~1%231');
  checks['a native handle makes one Card read without via and arrives at its filing station'] =
    handleRead('B~1#1') && dom.location.hash === '#/place/s-nat'
    && dom.arrivals.at(-1) === 'place:s-nat' && state.conn?.stationId === 's-nat'
    && state.card?.address === 'B~1#1' && state.excursion === null;
  reset();
  Object.assign(state, { card: model(), excursion });
  await dom.go('#/card/B~1%232');
  checks['a promoted handle makes one Card read without via and preserves the excursion at its Topic Home'] =
    handleRead('B~1#2') && dom.location.hash === '#/card/0%2F1' && dom.arrivals.at(-1) === '0/1'
    && state.card?.address === '0/1' && !state.conn && state.excursion === excursion;

  const rules = vm.runInNewContext(sources.portableRules + '\nZtPortableRules;', { URL, TextEncoder });
  const packNative = { ...native, coord: 'B~1/2', parent_coord_id: 's-mount' };
  const packageRows = [root, mount, packNative];
  const stations = packageRows.map((row) => ({
    station: row.coord_id, coord: row.coord, edge: row.edge, parent: row.parent_coord_id,
    address: row.home_address, title: row.title, origin: row.edge === 'root' ? 'root' : row.origin, state: 'in-package',
  }));
  const exported = {
    format: 'zt-portable-export', version: 4, exported: { archive_revision: 1 },
    tree: { id: 'B~1', root: 'B~1', kind: 'connection', workspace: 'human', title: 'Packaged subtree' },
    cards: [{ address: 'B~1', title: 'Packaged subtree', text: '' },
      { address: 'B/2', title: 'Foreign Card', text: '', workspace: 'agent' },
      { address: 'B~1#1', title: 'Native Card', text: '' }],
  };
  const coordinates = stations.map((station, i) => ({
    ...station, coord_id: station.station, is_filing: packageRows[i].is_filing,
    home_tree_key: packageRows[i].home_tree_key, home_role: packageRows[i].home_role,
  }));
  const portablePage = (data) => {
    const pack = rules.open(data);
    const dom = integrationPage(({ path, body }) => {
      const { status, body: data } = rules.respond(pack, body ? 'POST' : 'GET', path, body);
      return frontendResponse(data, status);
    }, { portable: true });
    dom.catalog(rules.respond(pack, 'GET', '/api/overview').body);
    return dom;
  };
  const portable = portablePage({ ...exported, coordinates,
    connection_tree: { handle: 'B~1', stations: coordinates, connections: [] },
  });
  const packaged = portable.page.state;
  await portable.go('#/card/B~1%231');
  checks['the exporter-shaped v4 native Handle resolves through Route C to its canonical station'] =
    packaged.card?.address === 'B~1#1' && packaged.conn?.stationId === 's-nat'
    && packaged.conn.station.is_filing === true && packaged.prepared?.treeUuid === 'B~1'
    && portable.location.hash === '#/place/s-nat' && portable.element('#toasts').children.length === 0
    && portable.requests.some((req) => req.path === '/api/card?at=B~1%231&places=1');
  await portable.go('#/card/B%2F2');
  checks['Portable opens the packaged foreign occurrence without a Home tree or error'] =
    packaged.card?.address === 'B/2' && packaged.conn?.tree.tree === 'B~1'
    && packaged.conn?.stationId === 's-mount' && portable.location.hash === '#/place/s-mount'
    && !portable.requests.some((req) => req.query.get('id') === 'B') && portable.element('#toasts').children.length === 0;

  const portableV3 = portablePage({ ...exported, version: 3, exported: undefined,
    connection_tree: { handle: 'B~1', stations, connections: [] },
  });
  await portableV3.go('#/card/B~1%231');
  const v3 = portableV3.page.preparedTrees.get('B~1');
  checks['a v3 Connection projection uses tree_role and opens its native station'] =
    v3?.rawTree.tree_role === 'connection' && v3.rawTree.role == null && v3.rawTree.kind == null && v3.role === 'connection'
    && portableV3.requests.some((req) => req.body?.tool === 'get_connection_tree')
    && portableV3.page.state.card?.address === 'B~1#1' && portableV3.page.state.conn?.stationId === 's-nat'
    && portableV3.location.hash === '#/place/s-nat' && portableV3.element('#toasts').children.length === 0;

  let legacyRevision = 1;
  const firstPages = [], published = [];
  const oldRow = connectionStation('s-old', 'B~1/1', 's-root', 'direct',
    { home_address: 'B~1#9', card_id: 'B~1#9', origin: 'native' });
  const newRow = { ...native, coord: 'B~1/1', parent_coord_id: 's-root' };
  const legacy = integrationPage(({ endpoint, body, query }) => {
    if (endpoint === 'overview') return frontendResponse(integrationOverview(legacyRevision, book(legacyRevision), host(legacyRevision)));
    if (endpoint === 'spreads') return frontendResponse({ current: null, spreads: [] });
    if (body?.tool === 'list_connection_trees') return frontendResponse({ trees: [host(legacyRevision)], archive_revision: legacyRevision });
    if (endpoint === 'tree' && query.get('view') === 'stations') {
      return frontendResponse({ tree: 'B~1', kind: 'connection', cards: host(legacyRevision).cards });
    }
    if (endpoint === 'resolve' && query.get('at') === 'place:s-nat') {
      return frontendResponse({ exists: true, coord_id: 's-nat', address: 'B~1#1' });
    }
    if (endpoint === 'connection' && body.tool === 'get_connection_tree') {
      const page = (coordinates, next_cursor = null) => frontendResponse(asLegacyConnection(integrationTree(
        'B~1', legacyRevision, coordinates, { root_coord_id: 's-root', next_cursor, connections: [] })));
      if (!body.args.cursor) {
        firstPages.push(legacyRevision);
        return page(legacyRevision === 1 ? [root, oldRow] : [root], legacyRevision + ':5000');
      }
      if (body.args.cursor === '1:5000') {
        legacyRevision = 2;
        return frontendResponse({ error: 'stale cursor' }, 400);
      }
      assert.equal(body.args.cursor, '2:5000');
      return page([newRow]);
    }
    if (endpoint === 'card') return frontendResponse(integrationCard('B~1#1', 'B~1', legacyRevision, { places: [newRow] }));
    if (body?.tool === 'list_coordinates' && body.args.at === 'place:s-nat') {
      return frontendResponse({ coordinates: [newRow], archive_revision: legacyRevision });
    }
    throw new Error('Unexpected legacy request: ' + endpoint);
  });
  legacy.catalog(integrationOverview(1, book(1), host(1)));
  const cache = legacy.page.preparedTrees;
  const cacheSet = cache.set.bind(cache);
  cache.set = (id, entry) => { if (id === 'B~1') published.push(entry.archive_revision); return cacheSet(id, entry); };
  await legacy.go('#/place/s-nat');
  const retried = cache.get('B~1');
  checks['HTTP 200 legacy resolve and tree shapes fall back to the Coordinate and Connection tools'] =
    legacy.requests[0]?.path === '/api/resolve?at=place%3As-nat'
    && legacy.requests[1]?.body?.tool === 'list_coordinates' && legacy.requests[1].body.args.at === 'place:s-nat'
    && legacy.requests.some((req) => req.path === '/api/tree?id=B~1&view=stations')
    && firstPages[0] === 1 && firstPages.slice(1).includes(2) && legacy.page.state.conn?.stationId === 's-nat';
  const cursors = legacy.requests.flatMap((req) => req.body?.args.cursor ? [req.body.args.cursor] : []);
  checks['a stale legacy cursor discards the partial tree and publishes only the coherent retry'] =
    cursors[0] === '1:5000' && cursors.slice(1).includes('2:5000')
    && published.length > 0 && published.every((rev) => rev === 2) && retried?.archive_revision === 2
    && retried.byCoordId?.size === 2 && retried.byCoordId.has('s-root') && retried.byCoordId.has('s-nat')
    && !retried.byCoordId.has('s-old') && legacy.page.state.conn?.tree.archive_revision === 2
    && legacy.page.state.card?.archive_revision === 2 && legacy.element('#toasts').children.length === 0;

  const secondPage = deferredResponse();
  const paged = integrationPage(({ endpoint, body, query }) => {
    if (endpoint === 'tree' && query.get('view') === 'stations') {
      return frontendResponse({ ...projection(1), coordinates: [root], next_cursor: '1:5000', total_coordinates: 2, connections: [] });
    }
    if (endpoint === 'connection' && body.tool === 'get_connection_tree') return secondPage.promise;
    if (endpoint === 'card') return frontendResponse(integrationCard('B~1', 'B~1', 1, { places: [root] }));
    throw new Error('Unexpected paged projection request: ' + endpoint);
  });
  paged.catalog(integrationOverview(1, book(1), host(1)));
  const paging = paged.go('#/conn/B~1');
  await new Promise(setImmediate);
  const pageReads = paged.requests.filter((req) => req.body?.tool === 'get_connection_tree');
  checks['a paged station projection requests its cursor before publishing a cache entry'] =
    paged.requests[0]?.path === '/api/tree?id=B~1&view=stations'
    && pageReads.length === 1 && pageReads[0].body.args.cursor === '1:5000'
    && pageReads[0].body.args.include_connections === false && !paged.page.preparedTrees.has('B~1');
  secondPage.resolve(frontendResponse(asLegacyConnection(integrationTree('B~1', 1, [newRow], { next_cursor: null }))));
  await paging;
  const complete = paged.page.preparedTrees.get('B~1');
  checks['the completed station projection caches both pages under the same revision'] =
    complete?.archive_revision === 1 && complete.rawTree.next_cursor === null
    && complete.byCoordId.size === 2 && complete.byCoordId.has('s-root') && complete.byCoordId.has('s-nat')
    && paged.page.state.conn?.stationId === 's-root' && paged.element('#toasts').children.length === 0;
  return checks;
})()"#);
}

#[test]
fn integration_known_places_permissions_switcher_cabinet_and_appearance_once() {
    check_frontend(r#"await (async () => {
  const checks = {};
  const inspector = integrationPage(() => { throw new Error('Inspector should use loaded places'); },
    { bindings: ', knownPlaces, coordinateInspector' });
  const { state: reader, knownPlaces, coordinateInspector, placesCache } = inspector.page;
  const station = connectionStation('s-mount', 'B~1/1', 's-root', 'direct', {
    home_address: 'B/2', card_id: 'B/2', is_filing: false, places: 3, can_edit_coordinate: true, can_edit_card: false,
    drift: { status: 'changed' }, portal: { tree: 'B', role: 'literature', cards: 4 },
  });
  const filing = mapCoordinate('filing', 'B/2', 'book-root', 'direct', {
    tree: 'B', tree_id: 'tid-B', tree_role: 'literature', card_id: 'B/2', host_workspace: 'human', can_edit_coordinate: true,
  });
  const light = { coord_id: station.coord_id, coord: station.coord, status: 'live',
    tree: 'B~1', is_filing: false, edge: 'direct', host_workspace: 'human', can_edit_coordinate: true };
  const another = { ...light, coord_id: 'elsewhere', coord: 'B~2/1', tree: 'B~2' };
  const allPlaces = [light, filing, another];
  const tree = integrationTree('B~1', 1, [station]);
  const card = integrationCard('B/2', 'B', 1, { writable: true });
  Object.assign(reader, { revision: 1, card, conn: { tree, station }, coordinatesByCard: new Map([['B/2', [station]]]) });
  const partial = knownPlaces('B/2');
  checks['one prepared occurrence out of three does not imply complete Places'] =
    partial.complete === false && partial.rows.length === 1;
  reader.conn.places = { coordinates: [light, filing], archive_revision: 1 };
  const connectionPlaces = knownPlaces('B/2');
  checks['the Connection reader supplies a complete merged list of Places'] =
    connectionPlaces.complete === true && connectionPlaces.rows.length === 2;
  reader.conn.places = null;
  reader.homeExtras = { address: 'B/2', places: { coordinates: allPlaces, archive_revision: 1 } };
  checks['a matching Home read also makes Places complete'] = knownPlaces('B/2').complete === true;
  reader.homeExtras = null;
  placesCache.revision = 1;
  placesCache.rows.set('B/2', allPlaces);
  const cachedPlaces = knownPlaces('B/2');
  const merged = cachedPlaces.rows.find((row) => row.coord_id === 's-mount');
  checks['cached Places complete the list and preserve the richer prepared station fields'] =
    cachedPlaces.complete === true && cachedPlaces.rows.length === 3
    && merged?.can_edit_card === false && merged.drift?.status === 'changed' && merged.portal?.tree === 'B';
  const actions = () => (coordinateInspector(reader.card)?.querySelectorAll('button') || []).map((button) => button.children[0]);
  const refileOffered = () => actions().includes('Refile here');
  checks['an editable coordinate cannot refile a Card its prepared station marks read-only'] =
    actions().includes('Add coordinate here') && !refileOffered();
  const { can_edit_card, ...unspecified } = station;
  reader.conn.station = unspecified;
  reader.coordinatesByCard.set('B/2', [unspecified]);
  const fallbackAllows = refileOffered();
  reader.card = { ...card, writable: false };
  const fallbackDenies = !refileOffered();
  reader.card = { ...card, writable: undefined };
  const unspecifiedDenies = !refileOffered();
  reader.conn.station = { ...unspecified, can_edit_card: true };
  reader.card = { ...card, writable: false };
  checks['refiling uses the station permission before Card writability and defaults to read-only'] =
    fallbackAllows && fallbackDenies && unspecifiedDenies && refileOffered();
  placesCache.rows.set('B/2', [light, another]);
  checks['a synthesized Home stamp without a coordinate ID cannot authorize refiling'] = !refileOffered();
  placesCache.rows.set('B/2', [light, { ...filing, edge: 'root' }, another]);
  checks['an explicit root filing cannot authorize refiling'] = !refileOffered();

  let revision = 1;
  const subtree = (n, workspace) => integrationTree('B~' + n, revision, [
    connectionStation('s' + n + '-root', 'B~' + n + '/0', null, 'root', {
      home_address: 'B~' + n, card_id: 'B~' + n, origin: 'native', tree: 'B~' + n, tree_id: 'tid-B~' + n,
      host: 'B~' + n, host_workspace: workspace,
    }),
  ], { attached_tree_id: 'tid-B', attached_to: revision === 1 ? 'B' : 'Renamed', tree_rev: 1,
    workspace, subtree_num: n, root_coord_id: 's' + n + '-root', mounted: 0, native: 0, connections: [] });
  const catalog = () => {
    const name = revision === 1 ? 'B' : 'Renamed';
    const fields = { tree_id: 'tid-B', crossings: revision === 1 ? { 'tid-B~2': subtree(2, 'agent') } : {} };
    const book = integrationTree(name, revision, mapBookRows(name), fields);
    const trees = revision === 1 ? [book] : [book, integrationTree('B', revision, mapBookRows(), { tree_id: 'decoy-book' })];
    return { ...integrationOverview(revision, ...trees, ...listing().trees), connection_list_writes: revision };
  };
  const listing = () => {
    const trees = revision === 1 ? [subtree(1, 'human'), subtree(2, 'agent')] : revision === 2 ? [subtree(1, 'human')] : [];
    return { archive_revision: revision, connection_list_writes: revision, trees };
  };
  const appearances = [], newBooks = [];
  const staleListing = deferredResponse(), coherentListing = deferredResponse();
  const slowSiblingCard = deferredResponse();
  let holdSiblingCard = false;
  let deletionListings = 0;
  const dom = integrationPage(({ endpoint, body, query }) => {
    const at = query.get('at');
    switch (endpoint) {
      case 'overview': return frontendResponse(catalog());
      case 'tree': {
        const key = query.get('id');
        if (key === 'B~1' && revision < 3) return frontendResponse(subtree(1, 'human'));
        if (key === 'B~2' && revision === 1) return frontendResponse(subtree(2, 'agent'));
        const book = catalog().trees.find((tree) => tree.tree === key);
        return book ? frontendResponse(book) : frontendResponse({ error: 'Tree removed' }, 404);
      }
      case 'card': {
        const host = [...catalog().trees, ...listing().trees].find((tree) => tree.coordinates.some((row) => row.home_address === at));
        if (!host) return frontendResponse({ error: 'Card removed' }, 404);
        const found = host.coordinates.find((row) => row.home_address === at);
        if (at === 'B~2' && holdSiblingCard) return slowSiblingCard.promise;
        return frontendResponse(integrationCard(at, host.tree, revision, {
          card_id: found.card_id, home_tree_id: host.tree_id, workspace: host.workspace, places: [{
            ...found, tree: host.tree, tree_id: host.tree_id, tree_role: host.role,
          }],
        }));
      }
      case 'resolve': {
        const host = listing().trees.find((tree) => at === 'place:' + tree.root_coord_id);
        return frontendResponse(host ? { exists: true, coord_id: host.root_coord_id, card_id: host.tree,
          host_tree: host.tree, host_tree_id: host.tree_id, host_role: 'connection', status: 'live',
          address: host.tree, archive_revision: revision,
        } : { exists: false, address: at, archive_revision: revision });
      }
      case 'spreads': return frontendResponse(null);
      case 'connection': {
        if (body.tool === 'list_connection_trees') {
          if (revision === 2) return (++deletionListings === 1 ? staleListing : coherentListing).promise;
          return frontendResponse(listing());
        }
        if (body.tool === 'get_connection_tree') {
          const tree = listing().trees.find((row) => row.tree === body.args.tree);
          return tree ? frontendResponse(asLegacyConnection(tree)) : frontendResponse({ error: 'Coordinate removed' }, 404);
        }
        assert.equal(body.tool, 'list_coordinates');
        const rows = listing().trees.flatMap((tree) => tree.coordinates).filter((row) =>
          body.args.card_id === row.card_id || body.args.at === 'place:' + row.coord_id);
        return frontendResponse({ coordinates: rows, archive_revision: revision });
      }
      case 'delete':
        if (!body.confirm) return frontendResponse({ confirm: 'del', lines: [], plan_hash: 'delete tree' });
        assert.equal(body.plan_hash, 'delete tree');
        revision++;
        return frontendResponse({ deleted: 1 });
      default: throw new Error('Unexpected request: ' + endpoint);
    }
  }, {
    cabinet: true,
    bindings: ', setMapTree, deleteTree',
    globals: {
      registerAppearance: (tree) => appearances.push(tree.tree),
      recordNewBook: (parent, workspace) => newBooks.push([parent.id, parent.key, parent.root, parent.role, workspace]),
    },
    setup: `
      const registerTree = rememberTreeResponse;
      rememberTreeResponse = (tree) => { registerAppearance(tree); return registerTree(tree); };
      renderStage = () => { renderSubtreeSwitcher(parentTreeContext()); renderCrossingSource(); };
      confirmPlan = async () => true;
      newConnectionTree = async (book) => recordNewBook(book, state.workspace);
    `,
  });
  const { state, refresh, readTree, setMapTree, deleteTree, renderCrossingSource } = dom.page;
  dom.catalog(catalog());
  await refresh(catalog());
  const cold = await readTree('B', 1);
  setMapTree(cold);
  checks['a newly prepared tree registers its appearance once'] = appearances.join() === 'B';
  appearances.length = 0;
  const beforeWarm = dom.requests.length;
  setMapTree(await readTree('B', 1));
  checks['warm Tree reads and map commits do not fetch or register its appearance again'] =
    appearances.length === 0 && dom.requests.length === beforeWarm;

  const switcher = dom.element('#subtree-switcher');
  const drawers = dom.element('#literature-drawers');
  const tabs = () => switcher.querySelectorAll('button.subtree-tab');
  const active = () => tabs().find((button) => button.getAttribute('aria-current') === 'location')?.dataset.tree;
  await dom.go('#/card/B');
  const tabNodes = tabs(), drawerNodes = [...drawers.children];
  assert.deepEqual(tabNodes.map((tab) => tab.dataset.tree), ['B', 'B~1', 'B~2']);
  assert.equal(active(), 'B');
  const originalStrip = switcher.querySelector('.subtree-tabs');
  originalStrip.scrollLeft = 40;
  for (const [index, tab] of tabNodes.entries()) { tab.left = 40 + index * 90; tab.w = 80; }
  const sameTabs = () => tabs().length === tabNodes.length && tabs().every((tab, i) => tab === tabNodes[i]);
  const sameDrawers = () => drawers.children.length === drawerNodes.length
    && drawers.children.every((drawer, i) => drawer === drawerNodes[i]);
  const humanDrawer = drawers.querySelector('[data-subtree="B~1"]');
  await dom.go('#/conn/B~1');
  checks['book to same-workspace subtree toggles the active tab in place and keeps the strip scrolled'] =
    sameTabs() && switcher.querySelector('.subtree-tabs') === originalStrip && originalStrip.scrollLeft === 40
    && active() === 'B~1' && tabNodes[0].getAttribute('aria-current') == null;
  const onSubtree = sameDrawers() && !!humanDrawer?.classList.contains('on');
  await dom.go('#/card/B');
  checks['the Cabinet toggles the active drawer in place within the same workspace'] =
    onSubtree && sameDrawers() && !humanDrawer.classList.contains('on');
  await dom.go('#/conn/B~1');
  Object.defineProperty(originalStrip, 'scrollWidth', { value: 360 });
  originalStrip.w = 220;
  dom.page.renderStage();
  const narrowedOverflows = originalStrip.classList.contains('overflow');
  originalStrip.w = 400;
  dom.page.renderStage();
  checks['width-only stage renders toggle the overflow mask without rebuilding the strip'] =
    narrowedOverflows && !originalStrip.classList.contains('overflow') && sameTabs() && active() === 'B~1'
    && switcher.querySelector('.subtree-tabs') === originalStrip && originalStrip.scrollLeft === 40;

  const siblingHost = await readTree('B~2', 1);
  assert.ok(dom.page.preparedTrees.get('B~2')?.byCoordId.has('s2-root'));
  holdSiblingCard = true;
  const beforeStation = dom.requests.length;
  const openingSibling = dom.go('#/place/s2-root');
  dom.advance(301);
  const siblingTab = switcher.querySelector('.subtree-tab[data-tree="B~2"]');
  checks['a slow place in another prepared host marks that tab while the surviving tab stays current'] =
    siblingTab?.classList.contains('pending-target') && siblingTab.getAttribute('aria-current') == null
    && active() === 'B~1' && state.conn?.tree.tree === 'B~1' && state.navigation.pendingTarget === 'place:s2-root'
    && dom.requests.slice(beforeStation).map((req) => req.path).join() === '/api/card?at=B~2&places=1';
  holdSiblingCard = false;
  slowSiblingCard.resolve(frontendResponse(integrationCard('B~2', 'B~2', 1, {
    workspace: 'agent', places: [siblingHost.byCoordId.get('s2-root')],
  })));
  await openingSibling;
  checks['the agent subtree stays in the book switcher and selects the agent Cabinet'] =
    sameTabs() && active() === 'B~2' && state.workspace === 'agent'
    && state.conn?.stationId === 's2-root' && !siblingTab.classList.contains('pending-target')
    && dom.element('#workspace-switch').querySelector('button.agent[aria-selected="true"]') != null
    && !drawers.querySelector('[data-subtree="B~2"]') && !drawers.querySelector('[data-subtree="B~1"]')
    && !!dom.element('#connection-drawers').querySelector('[data-tree="B~2"].on');
  const add = switcher.querySelector('button.add');
  const currentParent = state.overviewTreesById.get('tid-B');
  if (currentParent && add) {
    // The click observes a newer attachment context before a render can replace the button.
    state.overviewTreesById.set('tid-B', { ...currentParent, tree: 'Renamed', root: 'Renamed' });
    add.emit('click');
    state.overviewTreesById.set('tid-B', currentParent);
  }
  checks['New subtree reads the latest parent identity, key, root, role, and workspace on click'] =
    JSON.stringify(newBooks) === JSON.stringify([['tid-B', 'Renamed', 'Renamed', 'literature', 'agent']]);

  await dom.go('#/conn/B~1');
  assert.equal(state.conn?.tree.tree, 'B~1');
  const sibling = { ...subtree(2, 'agent'), root: 'B~2' };
  state.crossSourceTreeId = sibling.tree_id;
  const beforeDeletion = state.connListing;
  const survivingHost = state.conn?.tree;
  const deletingSibling = deleteTree(sibling);
  await new Promise(setImmediate);
  renderCrossingSource();
  checks['a sibling delete acknowledgment retains the crossing source until listing confirmation'] =
    revision === 2 && deletionListings === 1 && state.connListing === beforeDeletion && state.crossSourceTreeId === sibling.tree_id;
  // A response older than the warm listing cannot replace it.
  staleListing.resolve(frontendResponse({ ...listing(), connection_list_writes: 0 }));
  await deletingSibling;
  renderCrossingSource();
  checks['an older listing counter cannot clear the selected crossing source'] =
    state.connListing === beforeDeletion && state.crossSourceTreeId === sibling.tree_id;
  const retry = refresh(catalog());
  assert.equal(deletionListings, 2);
  coherentListing.resolve(frontendResponse(listing()));
  await retry;
  checks['the newer listing clears the deleted crossing source and keeps the unchanged host selected'] =
    state.connListing.connectionListWrites === 2 && state.connListing.trees.every((tree) => tree.tree_id !== sibling.tree_id)
    && state.crossSourceTreeId === null && state.conn?.tree === survivingHost
    && state.card?.address === 'B~1' && active() === 'B~1';

  const deletingActive = state.conn?.tree.tree_id === 'tid-B~1';
  await deleteTree({ ...subtree(1, 'human'), root: 'B~1' });
  const parentHash = dom.location.hash;
  if (parentHash === '#/card/Renamed') await dom.page.route();
  checks['deleting the active subtree returns to its renamed parent by immutable tree ID'] =
    deletingActive && parentHash === '#/card/Renamed' && state.card?.address === 'Renamed' && state.tree?.tree_id === 'tid-B';
  return checks;
})()"#);
}

#[test]
fn integration_appearance_clicks_patch_mounted_cards_and_keep_warm_books() {
    check_frontend(r#"await (async () => {
  const checks = {};
  const star = { style_id: 'star', name: 'Star', workspace: 'human', svg: '<svg/>', edge: '#125678' };
  const surface = { style_id: 'paper', name: 'Paper', workspace: 'human', svg: null, fill: '#ddffee' };
  const definitions = { star, paper: surface };
  let revision = 1, appearanceWrites = 0, markdown = 0, mapFacePaints = 0;
  let ids = [], treeStyle = null;
  const stamp = () => ({ archive_revision: revision, content_revision: 1, appearance_writes: appearanceWrites });
  const mounted = { card_id: 'shared', home_address: 'B~1#1', home_tree_key: 'B~1', home_tree_id: 'tid-B~1',
    home_role: 'connection', is_filing: false, can_style_card: true, places: 3 };
  const rows = mapBookRows().map((row) => ['c1', 'c3'].includes(row.coord_id) ? { ...row, ...mounted } : row);
  const otherRows = mapBookRows('Other').slice(0, 1).map((row) => ({ ...row, coord_id: 'other-root', card_id: 'other-card' }));
  const book = () => ({ ...integrationTree('B', revision, rows), ...stamp(), styles: definitions });
  const other = () => ({ ...integrationTree('Other', revision, otherRows), ...stamp() });
  const home = () => ({ ...integrationTree('B~1', revision), ...stamp(), subtree_num: 1,
    attached_tree_id: 'tid-B', attached_to: 'B', tree_style_id: treeStyle, can_style_tree: true, native: 1, mounted: 0 });
  const overview = () => ({ ...integrationOverview(revision, book(), other()), content_revision: 1,
    appearance_writes: appearanceWrites, spread_writes: 0, reset_gen: 0, styles: definitions });
  const dom = integrationPage(({ endpoint, body, query }) => {
    switch (endpoint) {
      case 'tree': return frontendResponse(query.get('id') === 'B' ? book() : other());
      case 'card': {
        const at = query.get('at');
        const shared = at === 'B~1#1';
        return frontendResponse(integrationCard(at, shared ? 'B~1' : at, revision, {
          ...stamp(), card_id: shared ? 'shared' : at === 'B' ? 'r0' : 'other-card',
          style_ids: shared ? ids : [], can_style_card: true, kind: 'regular', context: 'regular',
          authored_fingerprint: at, body: 'Body of ' + at, html: '<p>Body</p>',
        }));
      }
      case 'connection':
        assert.equal(body.tool, 'list_connection_trees');
        return frontendResponse({ ...stamp(), trees: [home()] });
      case 'spreads': return frontendResponse({ current: null, spreads: [] });
      case 'styles':
        return frontendResponse(query.has('bindings')
          ? { ...stamp(), styles: definitions, card_styles: { shared: ids },
              tree_styles: treeStyle ? { 'tid-B~1': treeStyle } : {} }
          : { ...stamp(), styles: Object.values(definitions) });
      case 'styles/create':
        definitions.core = { ...body, style_id: 'core' };
        revision++; appearanceWrites++;
        return frontendResponse({ ...stamp(), style: definitions.core, changed: true });
      case 'styles/update':
        if (body.name === 'Conflict') {
          return frontendResponse({ error: 'Definition conflicts', code: 'surface_style_conflict', count: 1 }, 409);
        }
        definitions[body.style_id] = { ...definitions[body.style_id], ...body };
        revision++; appearanceWrites++;
        return frontendResponse({ ...stamp(), style: definitions[body.style_id], changed: true });
      case 'styles/delete':
        delete definitions[body.style_id];
        ids = ids.filter((id) => id !== body.style_id);
        revision++; appearanceWrites++;
        return frontendResponse({ ...stamp(), style_id: body.style_id, changed: true });
      case 'card/styles/add':
      case 'card/styles/remove':
      case 'card/surface':
        assert.equal(body.at, 'shared');
        if (body.style_id === 'core') {
          definitions.peer = { ...surface, style_id: 'peer', name: 'Peer surface', fill: '#eeeecc' };
          ids = ['peer'];
          revision += 2; appearanceWrites += 2;
          return frontendResponse({ error: 'Attachment refused', code: 'surface_style_conflict' }, 409);
        }
        if (endpoint === 'card/styles/add') ids = [...ids, body.style_id];
        else if (endpoint === 'card/styles/remove') ids = ids.filter((id) => id !== body.style_id);
        else ids = [...ids.filter((id) => definitions[id]?.svg != null), ...(body.style_id ? [body.style_id] : [])];
        revision++; appearanceWrites++;
        return frontendResponse({ ...stamp(), card_id: 'shared', style_ids: ids, changed: true });
      case 'tree/style':
        assert.equal(body.tree, 'tid-B~1');
        treeStyle = body.style_id;
        revision++; appearanceWrites++;
        return frontendResponse({ ...stamp(), tree_id: body.tree, style_id: treeStyle, changed: true });
      default: throw new Error('Unexpected appearance request: ' + endpoint);
    }
  }, {
    cabinet: true,
    bindings: ', openCardStyle, openTreeAppearance, appearance, spreads, renderedCards, writeAppearance',
    globals: {
      recordMarkdown: () => { markdown++; },
      recordMapFacePaint: () => { mapFacePaints++; },
      ZtLock: { activeLock: () => null, refusalText: () => null, writeGate: () => ({ allowed: true }), cardState: () => null },
    },
    setup: `
      paintReader = renderReader;
      renderStage = () => { if (state.mode === 'map') map.render(); renderSubtreeSwitcher(parentTreeContext()); };
      buildSafeSvg = (markup) => markup ? svg('svg', {}) : null;
      const paintFace = applyCardAppearance;
      applyCardAppearance = (el, ...args) => {
        if (el.matches('.node')) recordMapFacePaint();
        return paintFace(el, ...args);
      };
      bodyNodes = () => { recordMarkdown(); return h('p', { text: 'Markdown' }); };
      wireMarkdown = wireUnitReader = paintDistant = requestDistant = () => {};
    `,
  });
  const { state, map, mapProbe, preparedTrees, renderedCards, readTree, refresh, spreads, appearance,
    openCardStyle, openTreeAppearance, writeAppearance, setMode } = dom.page;
  dom.catalog(overview());
  await refresh(overview());
  await dom.go('#/card/Other');
  const warmBook = preparedTrees.get('Other');
  await readTree('B', 1);
  await dom.go('#/place/c1');
  dom.nextFrame();
  assert.equal(state.card?.card_id, 'shared');
  const reader = dom.element('#reader'), overlay = dom.element('#overlay');
  const instances = ['c1', 'c3'].map((id) => mapProbe.els.get(id));
  assert.ok(instances.every(Boolean), 'both mounts must already be drawn');
  const head = reader.querySelector('.card-head');
  const md = reader.querySelector('.md');
  const drawer = dom.element('#literature-drawers').querySelector('[data-subtree="B~1"]');
  const switcher = dom.element('#subtree-switcher');
  const tab = switcher.querySelector('[data-tree-id="tid-B~1"]');
  assert.ok(head && md && drawer && tab);
  const renders = markdown, cache = [...renderedCards];
  spreads.flush = () => { throw new Error('Style writes must skip the Spread flush'); };
  const sameBody = () => markdown === renders && reader.querySelector('.md') === md && reader.querySelector('.card-head') === head
    && cache.every(([key, value]) => renderedCards.get(key) === value);
  const click = async (button, routes) => {
    assert.ok(button, routes);
    const from = dom.requests.length;
    button.emit('click');
    await new Promise(setImmediate);
    assert.equal(dom.requests.slice(from).map((request) => request.body ? request.endpoint : request.path).join(), routes);
    assert.ok(sameBody());
  };
  const faces = [...instances, head];
  const choice = (label) => overlay.querySelector(`.zt-style-option[aria-label="${label}"]`);
  await openCardStyle(state.card);
  await click(choice('Star'), 'card/styles/add');
  checks['one seal POST styles both mounts and the Reader head'] =
    faces.every((el) => el.querySelector('.zt-card-seal')?.getAttribute('aria-label') === 'Star');
  let rebuiltMounts = 0;
  for (const el of instances) {
    const replace = el.replaceChildren.bind(el);
    el.replaceChildren = (...children) => { rebuiltMounts++; return replace(...children); };
  }
  const paintsAfterPatch = mapFacePaints;
  map.render();
  checks['the first Map render after a seal patch preserves both mount faces and skips appearance work'] =
    rebuiltMounts === 0 && mapFacePaints === paintsAfterPatch;
  await click(choice('Paper'), 'card/surface');
  checks['one surface POST tints every mounted face in place'] =
    faces.every((el) => el.style['--zt-fill'] === surface.fill) && ['c1', 'c3'].every((id, i) => mapProbe.els.get(id) === instances[i]);
  await openTreeAppearance(home());
  await click(overlay.querySelector('.zt-tree-appearance').querySelector('.zt-style-option[aria-label="Star"]'), 'tree/style');
  checks['the Home seal is deduplicated and the existing drawer and tab take its ink'] =
    faces.every((el) => el.querySelector('.zt-home-seal') && !el.querySelector('.zt-card-seal'))
    && drawer.style['--tree-ink'] === star.edge && tab.style['--tree-ink'] === star.edge;
  await openTreeAppearance(home());
  await click(choice('Automatic palette'), 'tree/style');
  checks['clearing a Tree style removes its inline ink and restores the Card seals'] =
    faces.every((el) => el.querySelector('.zt-card-seal') && !el.querySelector('.zt-home-seal'))
    && drawer.style['--tree-ink'] === undefined && tab.style['--tree-ink'] === undefined
    && drawer === dom.element('#literature-drawers').querySelector('[data-subtree="B~1"]')
    && tab === dom.element('#subtree-switcher').querySelector('[data-tree-id="tid-B~1"]');
  const unrelated = mapProbe.els.get('c2');
  assert.ok(unrelated && unrelated.dataset.appliedStyles === '');
  let unrelatedMutations = 0;
  for (const [target, methods] of [[unrelated, ['replaceChildren', 'append', 'removeAttribute']],
    [unrelated.style, ['setProperty', 'removeProperty']]]) {
    for (const method of methods) {
      const mutate = target[method].bind(target);
      target[method] = (...args) => { unrelatedMutations++; return mutate(...args); };
    }
  }
  const fill = '#ffeecc';
  await writeAppearance('update', 'styles/update', { style_id: 'paper', fill });
  const definitionUpdated = faces.every((el) => el.style['--zt-fill'] === fill);
  await writeAppearance('delete', 'styles/delete', { style_id: 'paper' });
  checks['updating and deleting a definition patches only matching faces and keeps Reader Markdown'] =
    definitionUpdated && faces.every((el) => el.style['--zt-fill'] === undefined)
    && unrelatedMutations === 0 && rebuiltMounts === 0 && sameBody();

  await openTreeAppearance(home());
  await click(overlay.querySelector('.zt-tree-appearance').querySelector('.zt-style-option[aria-label="Star"]'), 'tree/style');
  const hiddenTab = switcher.querySelector('[data-tree-id="tid-B~1"]');
  hiddenTab.closest = (selector) => selector === '[hidden]' && switcher.hidden ? switcher : null;
  setMode('table');
  assert.ok(switcher.hidden);
  const newInk = '#654321';
  await writeAppearance('update', 'styles/update', { style_id: 'star', edge: newInk, name: 'Renamed Star' });
  const hiddenInkUpdated = hiddenTab.style['--tree-ink'] === newInk;
  setMode('map');
  const shownTab = switcher.querySelector('[data-tree-id="tid-B~1"]');
  checks['a definition change reaches hidden subtree tabs and keeps their ink and seals on return to Map'] =
    hiddenInkUpdated && !switcher.hidden && shownTab.style['--tree-ink'] === newInk
    && shownTab.querySelector('.zt-home-seal')?.getAttribute('aria-label') === 'Renamed Star';
  await openTreeAppearance(home());
  await click(choice('Automatic palette'), 'tree/style');
  await click(choice('Star'), 'card/styles/remove');
  checks['removing the seal clears every visible occurrence'] = faces.every((el) => !el.querySelector('.zt-seals'));
  await click(overlay.querySelector('[aria-label="Create and apply Core"]'), 'styles/create,card/surface,/api/styles?bindings=1');
  checks['a picker conflict reconciles the list and mounted faces while preserving a successful starter creation'] =
    appearance.definitions.has('core') && !appearance.cardBindings.get('shared').includes('core')
    && overlay.querySelector('.zt-style-picker').querySelector('.msg').textContent === 'Attachment refused'
    && choice('Peer surface')?.getAttribute('aria-checked') === 'true'
    && faces.every((el) => el.style['--zt-fill'] === '#eeeecc');
  overlay.querySelector('[aria-label="Edit Peer surface"]').emit('click');
  const editor = overlay.querySelector('.zt-style-editor');
  editor.querySelector('input[type="text"]').value = 'Conflict';
  const beforeEditor = dom.requests.length;
  editor.querySelector('form').emit('submit');
  await new Promise(setImmediate);
  checks['a style editor conflict keeps the draft open and requests authoritative bindings'] =
    editor.isConnected && editor.querySelector('.msg').textContent.includes('Definition conflicts')
    && dom.requests.slice(beforeEditor).map(({ path }) => path).join() === '/api/styles/update,/api/styles?bindings=1'
    && choice('Peer surface')?.getAttribute('aria-checked') === 'true';
  editor.querySelectorAll('button.btn').find((button) => button.textContent === 'Cancel').emit('click');
  await click(choice('Plain (no surface)'), 'card/surface');
  checks['clearing the surface restores the existing faces'] = faces.every((el) => el.style['--zt-fill'] === undefined);
  overlay.querySelector('.zt-style-picker').querySelector('.btn').emit('click');
  const from = dom.requests.length;
  await dom.go('#/card/Other');
  checks['navigating back to a warm book after style writes keeps its Tree and Markdown DOM'] =
    state.card?.card_id === 'other-card' && state.routeHash === '#/card/Other' && !state.navigation.pending
    && preparedTrees.get('Other') === warmBook && !dom.requests.slice(from).some((request) => request.endpoint === 'tree')
    && markdown === renders;
  return checks;
})()"#);
}

#[test]
fn integration_appearance_rejects_stale_responses_and_uses_permanent_identities() {
    check_frontend(r#"await (async () => {
  const star = { style_id: 'star', name: 'Star', svg: '<svg/>' };
  const paper = { style_id: 'paper', name: 'Paper', fill: '#ddffee' };
  const old = deferredResponse(), order = [];
  const dom = integrationPage(({ endpoint }) => {
    order.push(endpoint);
    assert.equal(endpoint, 'card/styles/add');
    return old.promise;
  }, {
    bindings: ', appearance, registerStyles, effectiveStyleIds, effectiveTreeStyleId, commitAppearance, writeAppearance, enqueueAppearance',
  });
  const { state, appearance, registerStyles, effectiveStyleIds, effectiveTreeStyleId, commitAppearance,
    writeAppearance, enqueueAppearance } = dom.page;
  dom.catalog({ ...integrationOverview(10), content_revision: 9, appearance_writes: 1, reset_gen: 0, styles: { star, paper } });
  const card = { card_id: 'original', address: 'B/2', style_ids: ['star', 'paper'] };
  const reused = { card_id: 'replacement', address: 'B/2', style_ids: ['paper'] };
  const stamp = (writes) => ({ archive_revision: 9 + writes, content_revision: 9, appearance_writes: writes });
  const held = enqueueAppearance(() => writeAppearance('card', 'card/styles/add', { at: card.card_id, style_id: 'star' }));
  const afterHeld = enqueueAppearance(() => order.push('second dialog'));
  await new Promise(setImmediate);
  assert.equal(order.join(), 'card/styles/add', 'the second dialog must wait for the first');
  await commitAppearance('card', { ...stamp(2), card_id: card.card_id, style_ids: [] });
  await commitAppearance('tree', { ...stamp(3), tree_id: 'tid-B', style_id: null });
  await commitAppearance('delete', { ...stamp(4), style_id: 'star' });
  old.resolve(frontendResponse({ ...stamp(1), card_id: card.card_id, style_ids: ['star'], changed: false }));
  await Promise.all([held, afterHeld]);
  registerStyles({ star }, 11);
  await commitAppearance('update', { ...stamp(1), style: star });
  state.card = reused;
  return {
    'overlapping dialogs serialize and an older answer cannot overwrite a newer binding':
      order.join() === 'card/styles/add,second dialog' && appearance.revision === 13
      && appearance.cardBindings.get(card.card_id)?.length === 0,
    'the tombstone blocks stale definitions and embedded bindings':
      appearance.deleted.has('star') && !appearance.definitions.has('star')
      && effectiveStyleIds({ card_id: 'untouched', style_ids: ['star'] }).length === 0,
    'an explicit empty Card binding overrides embedded styles after moving':
      effectiveStyleIds({ ...card, address: 'C/3' }, { card_id: card.card_id, style_ids: ['paper'] }).length === 0,
    'reusing an address for a different identity cannot inherit that binding':
      effectiveStyleIds(reused).join() === 'paper',
    'a null Tree binding overrides its embedded style by permanent ID':
      appearance.treeBindings.has('tid-B') && effectiveTreeStyleId('tid-B', 'paper') === null
      && effectiveTreeStyleId('replacement-tree', 'paper') === 'paper',
  };
})()"#);
}

#[test]
fn integration_poll_uses_lightweight_appearance_and_spread_reads_until_reset() {
    check_frontend(r#"await (async () => {
  const checks = {};
  let revision = 1, appearanceWrites = 0, spreadWrites = 0, resetGen = 0;
  let activeBindings = { original: ['star'] };
  let markdown = 0, featurePaints = 0;
  const star = { style_id: 'star', name: 'Star', svg: '<svg/>' };
  const styles = () => appearanceWrites && !resetGen ? { star } : {};
  const book = () => ({ ...integrationTree('B', revision, mapBookRows()), content_revision: 1 });
  const overview = () => ({ ...integrationOverview(revision, book()), content_revision: 1, connection_list_writes: 0,
    appearance_writes: appearanceWrites, spread_writes: spreadWrites, reset_gen: resetGen, locks: 'unchanged', styles: styles(),
    features: { search: !appearanceWrites, ask: true, reply: true } });
  const dom = integrationPage(({ endpoint, body, query }) => {
    switch (endpoint) {
      case 'overview': return frontendResponse(overview());
      case 'tree': return frontendResponse(book());
      case 'styles':
        assert.equal(query.get('bindings'), '1');
        return frontendResponse({ styles: styles(), card_styles: activeBindings, tree_styles: {},
          archive_revision: revision, reset_gen: resetGen, appearance_writes: appearanceWrites });
      case 'spreads': return frontendResponse({ current: 'open', spreads: [{ id: 'open', name: 'Spread ' + spreadWrites, cards: [] }] });
      case 'connection':
        assert.equal(body.tool, 'list_connection_trees');
        return frontendResponse({ trees: [], archive_revision: revision, connection_list_writes: 0, reset_gen: resetGen });
      default: throw new Error('Unexpected poll request: ' + endpoint);
    }
  }, {
    bindings: ', appearance, effectiveStyleIds, watchForChanges, renderedBody, renderedCards, spreads',
    globals: { recordMarkdown: () => { markdown++; }, featurePainted: () => { featurePaints++; } },
    setup: `
      bodyNodes = () => { recordMarkdown(); return h('p', { text: 'Markdown' }); };
      wireMarkdown = wireUnitReader = () => {};
      paintFeatures = featurePainted;
    `,
  });
  const { state, appearance, effectiveStyleIds, watchForChanges, refresh, readTree, preparedTrees,
    renderedBody, renderedCards, spreads } = dom.page;
  dom.catalog(overview());
  state.navigation = { pending: false };
  await refresh(overview());
  featurePaints = 0;
  await readTree('B', 1);
  const warm = preparedTrees.get('B');
  const card = integrationCard('B/1', 'B', 1, {
    content_revision: 1, card_id: 'original', style_ids: ['star'], workspace: 'human',
    body: 'Body', html: '<p>Body</p>', authored_fingerprint: 'authored',
  });
  const md = renderedBody(card);
  const poll = async (paths) => {
    const from = dom.requests.length;
    await watchForChanges();
    assert.deepEqual(dom.requests.slice(from).map((request) => request.path).sort(), paths.split(',').sort());
  };
  revision++; appearanceWrites++;
  await poll('/api/overview,/api/styles?bindings=1');
  checks['external styles sync the bindings and feature flags while keeping Tree and Markdown caches'] =
    appearance.appearanceWrites === 1 && state.appearanceWrites === 1 && appearance.cardBindings.get('original')?.join() === 'star'
    && preparedTrees.get('B') === warm && renderedBody({ ...card, archive_revision: revision }) === md
    && markdown === 1 && featurePaints === 1 && state.overview.features.search === false;
  spreadWrites++;
  await poll('/api/overview,/api/spreads');
  checks['external Spread saves only read the Spread and keep the prepared Tree'] =
    preparedTrees.get('B') === warm && spreads.now()?.name === 'Spread 1' && state.spreadWrites === 1;
  revision++; appearanceWrites++; spreadWrites++;
  activeBindings = {};
  await poll('/api/overview,/api/styles?bindings=1,/api/spreads');
  checks['one poll can sync both counters and a sparse bindings snapshot clears stale embedded styles'] =
    state.appearanceWrites === 2 && state.spreadWrites === 2 && preparedTrees.get('B') === warm
    && renderedCards.size === 1 && spreads.now()?.name === 'Spread 2' && effectiveStyleIds(card).length === 0;
  appearance.deleted.add('obsolete');
  resetGen++;
  // Raw SQL recovery can bump reset_gen with all other stamps unchanged.
  await poll('/api/overview,/api/connection,/api/styles?bindings=1,/api/spreads');
  checks['a reset clears appearance, prepared Trees, and rendered Markdown even at the same revision'] =
    state.resetGen === 1 && appearance.bindingsComplete && appearance.bindingResetGen === 1
    && appearance.revision === revision && appearance.appearanceWrites === appearanceWrites
    && state.connListing?.resetGen === 1
    && appearance.definitions.size === 0 && appearance.cardBindings.size === 0 && appearance.treeBindings.size === 0
    && appearance.deleted.size === 0 && preparedTrees.size === 0 && renderedCards.size === 0;
  return checks;
})()"#);
}

#[test]
fn integration_delayed_appearance_post_cannot_overwrite_newer_poll() {
    check_frontend(r#"await (async () => {
  const paper = { style_id: 'paper', name: 'Paper', fill: '#aabbcc' };
  const star = { style_id: 'star', name: 'Star', svg: '<svg/>' };
  const styles = { paper, star };
  const stamp = (revision, writes) => ({ archive_revision: revision, content_revision: 9, appearance_writes: writes });
  const overview = (revision, writes) => ({
    ...integrationOverview(revision), content_revision: 9, appearance_writes: writes, reset_gen: 0, styles,
  });
  const bindings = (revision, writes, ids) => ({
    ...stamp(revision, writes), styles, card_styles: { original: ids }, tree_styles: {},
  });
  const failed = deferredResponse();
  let bindingReads = 0;
  const dom = integrationPage(({ path }) => {
    if (path === '/api/overview') return frontendResponse(overview(12, 3));
    if (path === '/api/connection') return frontendResponse({ trees: [], archive_revision: 12 });
    assert.equal(path, '/api/styles?bindings=1');
    if (++bindingReads === 1) return frontendResponse(bindings(10, 1, ['paper']));
    if (bindingReads === 2) return failed.promise;
    return frontendResponse(bindings(12, 3, []));
  }, { bindings: ', appearance, commitAppearance, syncAppearanceBindings, watchForChanges' });
  const { state, appearance, commitAppearance, syncAppearanceBindings, watchForChanges } = dom.page;
  dom.catalog(overview(10, 1));
  assert.equal(await syncAppearanceBindings(), true);
  state.card = { card_id: 'original', style_ids: ['paper'] };
  state.navigation = { pending: false };
  state.spreadWrites = 0;
  state.spreadsNeedsSync = false;

  const poll = watchForChanges();
  await new Promise(setImmediate);
  assert.equal(bindingReads, 2);
  assert.equal(state.revision, 12);
  assert.equal(appearance.appearanceWrites, 1);
  assert.equal(state.overview.appearance_writes, 3);
  const cardReply = await commitAppearance('card', { ...stamp(11, 2), card_id: 'original', style_ids: ['star'] });
  failed.resolve(frontendResponse({ error: 'Unavailable' }, 503));
  await poll;
  const createReply = await commitAppearance('create', { ...stamp(11, 2), style: { ...star, style_id: 'delayed' } });
  const from = dom.requests.length;
  const pollSurvived = cardReply === false && createReply === false
    && appearance.cardBindings.get('original')?.join() === 'paper' && state.card.style_ids.join() === 'paper'
    && !appearance.definitions.has('delayed') && state.overview.appearance_writes === 3;
  await watchForChanges();
  return {
    'delayed card and create replies leave the newer poll and current binding intact': pollSurvived,
    'the next poll retries the failed snapshot and applies the newer bindings':
      dom.requests.slice(from).map(({ path }) => path).join() === '/api/overview,/api/styles?bindings=1'
      && appearance.bindingsComplete && appearance.bindingResetGen === 0
      && appearance.revision === 12 && appearance.appearanceWrites === 3 && state.appearanceWrites === 3
      && state.overview.appearance_writes === 3 && appearance.cardBindings.get('original')?.length === 0
      && state.card.style_ids.length === 0,
  };
})()"#);
}

#[test]
fn integration_lens_benchmark_matches_literature_link_neighborhoods() {
    check_frontend(r#"(() => {
  const { execFileSync } = require('node:child_process');
  const { mkdtempSync, writeFileSync, unlinkSync, rmdirSync } = require('node:fs');
  const { tmpdir } = require('node:os');
  const { join } = require('node:path');
  const coordinates = [mapCoordinate('root', 'B', null, 'root'), mapCoordinate('stem', 'B/1', 'root', 'direct')];
  for (const [index, side] of ['a', 'b', 'c'].entries()) {
    for (let i = 1; i <= 6; i++) {
      const address = 'B/1' + ('|' + side).repeat(i);
      const parent = i === 1 ? 'stem' : side + (i - 1);
      coordinates.push(mapCoordinate(side + i, address, parent, 'side', { slot: index + 1 }));
    }
  }
  const repeated = 'Other/1', foreign = 'Other/2', local = coordinates.find((row) => row.coord_id === 'b6').home_address;
  const firstSource = 'Other/3', secondSource = 'Other/4';
  const mountHomes = { a2: repeated, a4: repeated, a6: foreign, c5: firstSource, c6: secondSource };
  for (const row of coordinates) {
    const home = mountHomes[row.coord_id];
    if (!home) continue;
    Object.assign(row, { home_address: home, home_tree_id: 'tid-Other', home_tree_key: 'Other',
      card_id: home, is_filing: false, origin: 'mount' });
  }
  const answer = integrationTree('B', 1, coordinates, {
    content_revision: 1,
    coordinate_cards: {
      [repeated]: { address: repeated, card_id: repeated, links: [], title: 'Repeated mount' },
      [foreign]: { address: foreign, card_id: foreign, links: [local], title: 'Foreign source' },
      [firstSource]: { address: firstSource, card_id: firstSource, links: [local], title: 'First one-way mount' },
      [secondSource]: { address: secondSource, card_id: secondSource, links: [local], title: 'Second one-way mount' },
    },
  });
  answer.cards.find((card) => card.address === local).links = [foreign];
  const dir = mkdtempSync(join(tmpdir(), 'zt-lens-'));
  const file = join(dir, 'literature.json');
  writeFileSync(file, JSON.stringify(answer));
  let benchmark;
  try {
    benchmark = JSON.parse(execFileSync(process.execPath, [sources.lensBenchmark, file], { encoding: 'utf8' }));
  } finally {
    unlinkSync(file);
    rmdirSync(dir);
  }

  const { page } = mapPage({ bindings: ', prepareTree, setMapTree' });
  const { state, map, mapProbe, ZtLayout: layout } = page;
  const entry = page.prepareTree(answer);
  page.setMapTree(entry);
  Object.assign(state, { contentRevision: 1, revision: 1 });
  const { outline } = entry;
  const summaries = [...answer.cards, ...Object.values(answer.coordinate_cards)];
  let worst = { at: null, lens: 0 }, structuralMax = 0;
  let linkedNeighborhood = false;
  for (const id of outline.order) {
    const { home_address: home, card_id: cardId } = entry.byCoordId.get(id);
    const summary = summaries.find((card) => card.address === home);
    const inbound = answer.cards.filter((card) => card.links.includes(home)).map((card) => card.address);
    state.activeCoordId = id;
    state.card = integrationCard(home, home.startsWith('Other/') ? 'Other' : 'B', 1, {
      card_id: cardId, content_revision: 1, outbound: summary.links.map((address) => ({ address })),
      inbound_near: inbound.length <= 16 ? inbound : null,
    });
    map.render();
    const view = mapProbe.snapshot().view;
    assert.equal(view.focus, id);
    if (id === 'a6') linkedNeighborhood = view.index.get('b6')?.role === 'linked' && state.linkedOut.has('b6');
    if (view.nodes.length > worst.lens) worst = { at: id, lens: view.nodes.length };
    structuralMax = Math.max(structuralMax, layout.focusLens(outline, id).nodes.length);
  }
  const [measured] = benchmark.trees;
  assert.equal(benchmark.trees.length, 1);
  assert.equal(worst.lens, 15);
  return {
    'the real Literature benchmark measures the browser lens with linked coordinate-only Cards and repeated mounts':
      benchmark.ok && measured.tree === 'B' && measured.measured === outline.order.length
      && measured.cards === coordinates.length && measured.whole === coordinates.length
      && measured.at === worst.at && measured.lens === worst.lens && measured.lens > structuralMax
      && linkedNeighborhood && entry.coordinatesByCard.get(repeated)?.length === 2,
  };
})()"#);
}

#[test]
fn integration_late_bindings_cannot_undo_a_newer_style_library() {
    check_frontend(r#"await (async () => {
  const star = { style_id: 'star', name: 'Star', svg: '<svg/>' };
  const paper = { style_id: 'paper', name: 'Paper', fill: '#aabbcc' };
  const late = deferredResponse(), afterReset = deferredResponse();
  const dom = integrationPage(({ path }) => {
    assert.equal(path, '/api/styles?bindings=1');
    return dom.requests.length === 1 ? late.promise : afterReset.promise;
  }, { bindings: ', appearance, replaceStyles, commitAppearance, syncAppearanceBindings, resetArchiveView' });
  const { appearance, replaceStyles, commitAppearance, syncAppearanceBindings, resetArchiveView } = dom.page;
  dom.catalog({ ...integrationOverview(10), content_revision: 9, appearance_writes: 1, reset_gen: 0, styles: { star, paper } });
  const stamp = (revision) => ({
    archive_revision: revision, content_revision: 9, appearance_writes: revision - 9,
  });
  await commitAppearance('card', { ...stamp(10), card_id: 'original', style_ids: ['paper'], changed: false });
  const pending = syncAppearanceBindings();
  assert.equal(replaceStyles(new Map([['paper', paper]]), 12), true);
  late.resolve(frontendResponse({ ...stamp(11), styles: { star, paper }, card_styles: { original: ['star'] }, tree_styles: {} }));
  const rejectedBindings = await pending === false;
  const rejectedMutation = await commitAppearance('update', { ...stamp(11), style: { ...paper, name: 'Stale' } }) === false;
  const delayedCreate = await commitAppearance('create', { ...stamp(11), style: star });
  const deletionSurvived = rejectedBindings && rejectedMutation && delayedCreate === false
    && appearance.revision === 10 && appearance.definitionBaseline === 12 && appearance.deleted.has('star')
    && !appearance.definitions.has('star') && appearance.definitions.get('paper').name === 'Paper'
    && appearance.cardBindings.get('original').join() === 'paper';
  const fromOldArchive = syncAppearanceBindings();
  resetArchiveView(1);
  dom.catalog({ ...integrationOverview(9), content_revision: 9, appearance_writes: 0, reset_gen: 1, styles: {} });
  afterReset.resolve(frontendResponse({ ...stamp(13), styles: { star }, card_styles: {}, tree_styles: {} }));
  return {
    'an R11 binding, update, or create cannot undo an R12 library deletion or lower the baseline': deletionSurvived,
    'bindings from the previous archive cannot cross a reset at the same content revision':
      await fromOldArchive === false && !appearance.bindingsComplete && appearance.bindingResetGen === null
      && appearance.definitions.size === 0 && appearance.definitionBaseline === 9,
  };
})()"#);
}

#[test]
fn integration_spreads_retry_failed_loads_and_drop_previous_archive_edits() {
    check_frontend(r#"await (async () => {
  let resetGen = 0, spreadWrites = 4, failRead = true;
  const oldSave = deferredResponse();
  const documentAt = () => ({
    current: 'remote', spreads: [{ id: 'remote', name: 'Archive ' + resetGen, cards: [] }],
  });
  const overview = () => ({
    ...integrationOverview(1), content_revision: 1, appearance_writes: 0, spread_writes: spreadWrites,
    reset_gen: resetGen, styles: {},
  });
  const dom = integrationPage(({ endpoint, body }) => {
    switch (endpoint) {
      case 'overview': return frontendResponse(overview());
      case 'connection': return frontendResponse({ trees: [], archive_revision: 1, content_revision: 1 });
      case 'styles': return frontendResponse({ styles: {}, card_styles: {}, tree_styles: {},
        archive_revision: 1, appearance_writes: 0, reset_gen: resetGen });
      case 'spreads':
        if (body) return oldSave.promise;
        return failRead ? frontendResponse({ error: 'Disconnected' }, 503) : frontendResponse(documentAt());
      default: throw new Error('Unexpected Spread request: ' + endpoint);
    }
  }, { bindings: ', spreads, watchForChanges', setup: 'requestDistant = () => {};' });
  const { state, refresh, spreads, watchForChanges } = dom.page;
  await refresh(overview());
  const firstFailed = state.spreadWrites == null && state.spreadsNeedsSync && !spreads.now();
  failRead = false;
  const beforeRetry = dom.requests.length;
  await watchForChanges();
  const firstRetried = firstFailed && !state.spreadsNeedsSync && state.spreadWrites === 4
    && spreads.now()?.name === 'Archive 0'
    && dom.requests.slice(beforeRetry).map(({ path }) => path).join() === '/api/overview,/api/spreads';
  spreadWrites++;
  failRead = true;
  await watchForChanges();
  const pollFailed = state.spreadsNeedsSync && state.spreadWrites === 4;
  failRead = false;
  await watchForChanges();
  const pollRetried = pollFailed && !state.spreadsNeedsSync && state.spreadWrites === 5;

  const posts = () => dom.requests.filter(({ endpoint, body }) => endpoint === 'spreads' && body);
  spreads.create('Old debounce');
  resetGen++; spreadWrites = 0;
  await refresh();
  dom.advance(500);
  await new Promise(setImmediate);
  const debouncedEditDropped = posts().length === 0 && spreads.now()?.name === 'Archive 1'
    && spreads.doc.spreads.length === 1 && state.spreadWrites === 0 && !state.spreadsNeedsSync;

  spreads.create('Old in-flight save');
  const saving = spreads.flush();
  assert.equal(posts().length, 1);
  assert.equal(posts()[0].body.doc.spreads.at(-1).name, 'Old in-flight save');
  spreads.create('Old queued edit');
  resetGen++;
  await watchForChanges();
  oldSave.resolve(frontendResponse({ saved: posts()[0].body.doc }));
  await saving;
  dom.advance(500);
  await new Promise(setImmediate);
  return {
    'failed initial and polling reads retry without another Spread counter change': firstRetried && pollRetried,
    'an archive reset detected by refresh cancels dirty debounced edits': debouncedEditDropped,
    'an old save reply cannot replace the new archive Spread or post queued edits':
      posts().length === 1 && spreads.now()?.name === 'Archive 2' && spreads.doc.spreads.length === 1,
  };
})()"#);
}

#[test]
fn integration_tree_and_resolve_reads_follow_content_revision() {
    check_frontend(r#"await (async () => {
  const laterCatalog = deferredResponse(), resolveBatch = deferredResponse(), obsoleteBatch = deferredResponse();
  const tree = (revision) => integrationTree('B', revision, mapBookRows(), { content_revision: revision });
  const overview = (revision) => ({
    ...integrationOverview(revision, tree(revision)), content_revision: revision, appearance_writes: 0,
    spread_writes: 0, reset_gen: 0, styles: {},
  });
  const dom = integrationPage(({ endpoint, query }) => {
    switch (endpoint) {
      case 'overview': return laterCatalog.promise;
      case 'tree': return frontendResponse(tree(2));
      case 'connection': return frontendResponse({ trees: [], archive_revision: 2, content_revision: 2 });
      case 'styles': return frontendResponse({ styles: {}, card_styles: {}, tree_styles: {},
        archive_revision: 2, appearance_writes: 0, reset_gen: 0 });
      case 'spreads': return frontendResponse({ current: null, spreads: [] });
      case 'resolve': return query.get('ats') === 'Other/1' ? resolveBatch.promise : obsoleteBatch.promise;
      default: throw new Error('Unexpected content request: ' + endpoint);
    }
  }, { bindings: ', appearance, commitAppearance, hydrateNodes, lookupNode, localNodes, prepareTree, watchForChanges' });
  const { state, preparedTrees, readTree, lookupNode, localNodes, prepareTree, hydrateNodes, commitAppearance,
    watchForChanges } = dom.page;
  dom.catalog(overview(1));
  state.navigation = { pending: true };
  state.prepared = prepareTree(tree(2));
  const activeHidden = !lookupNode('B/2') && !Array.from(localNodes()).some((card) => card.address === 'B/2');
  state.prepared = null;
  const fromNewerTree = assert.rejects(readTree('B', 1), { code: 'archive_moved' });
  await new Promise(setImmediate);
  const poll = watchForChanges();
  const waitingForCatalog = state.contentRevision === 1 && !preparedTrees.has('B')
    && dom.requests.some(({ endpoint }) => endpoint === 'overview');
  laterCatalog.resolve(frontendResponse(overview(2)));
  await Promise.all([fromNewerTree, poll]);
  await readTree('B', 2);
  const warm = preparedTrees.get('B');

  const reads = hydrateNodes(['Other/1']);
  await commitAppearance('card', {
    archive_revision: 3, content_revision: 2, appearance_writes: 1, card_id: 'unrelated', style_ids: [],
  });
  const row = (address) => ({ exists: true, address, title: 'Resolved', links: [] });
  resolveBatch.resolve(frontendResponse({
    archive_revision: 2, content_revision: 2, resolved: { 'Other/1': row('Other/1') },
  }));
  const accepted = await reads && lookupNode('Other/1')?.title === 'Resolved';
  const obsolete = hydrateNodes(['Other/2']);
  obsoleteBatch.resolve(frontendResponse({
    archive_revision: 1, content_revision: 1, resolved: { 'Other/2': row('Other/2') },
  }));
  return {
    'active lookups and the tree cache await the matching catalog': activeHidden && waitingForCatalog
      && warm?.content_revision === 2 && state.contentRevision === 2,
    'a style-only write preserves a pending resolve batch and the prepared tree':
      accepted && state.revision === 3 && preparedTrees.get('B') === warm,
    'resolve still rejects a response from a different content revision': !await obsolete && !lookupNode('Other/2'),
  };
})()"#);
}

#[test]
fn integration_crossing_source_uses_the_connection_listing_counter() {
    check_frontend(r#"await (async () => {
  const book = integrationTree('B', 6, mapBookRows(), { content_revision: 6 });
  const overview = (revision, connectionListWrites) => ({
    ...integrationOverview(revision, book), content_revision: 6, appearance_writes: revision - 6,
    connection_list_writes: connectionListWrites, spread_writes: 0, reset_gen: 0, styles: {},
  });
  const source = integrationTree('B~1', 6, [], { attached_tree_id: book.tree_id, attached_to: 'B', subtree_num: 1 });
  const reply = deferredResponse();
  const dom = integrationPage(({ endpoint }) => {
    if (endpoint === 'connection') return reply.promise;
    if (endpoint === 'spreads') return frontendResponse({ current: null, spreads: [] });
    if (endpoint === 'styles') return frontendResponse({
      archive_revision: 7, content_revision: 6, appearance_writes: 1, styles: {}, card_styles: {}, tree_styles: {},
    });
    throw new Error('Unexpected crossing request: ' + endpoint);
  }, {
    bindings: ', prepareTree, setMapTree, commitAppearance, takeConnectionListing',
    setup: 'renderStage = renderCrossingSource;',
  });
  const { state, prepareTree, setMapTree, commitAppearance, refresh, renderCrossingSource } = dom.page;
  dom.catalog(overview(6, 5));
  state.navigation = { pending: false };
  setMapTree(prepareTree(book));
  dom.page.takeConnectionListing({ trees: [source], archive_revision: 6, connection_list_writes: 5 });
  state.crossSourceTreeId = source.tree_id;
  await commitAppearance('card', {
    archive_revision: 7, content_revision: 6, appearance_writes: 1, card_id: 'r0', style_ids: [],
  });
  const update = refresh(overview(7, 6));
  renderCrossingSource();
  const unconfirmed = state.crossSourceTreeId === source.tree_id && state.connListing.connectionListWrites === 5;
  reply.resolve(frontendResponse({ trees: [], archive_revision: 6, content_revision: 5, connection_list_writes: 6 }));
  await update;
  return {
    'the new listing counter confirms source removal independently of the content and appearance stamps':
      unconfirmed && state.connListing.connectionListWrites === 6
      && state.tree.archive_revision === 6 && state.crossSourceTreeId === null,
  };
})()"#);
}

#[test]
fn m6_parent_tree_context_unifies_all_three_roles_and_topic_zero() {
    check_frontend(r#"await (async () => {
  const topic = (key) => integrationTree(key, 1, [mapCoordinate('root-' + key, key + '/0', null, 'root')],
    { kind: 'topic', role: 'topic', root: key + '/0', tree_rev: 1 });
  const zero = topic('0'), one = topic('1');
  const book = integrationTree('Hart1995', 1, mapBookRows('Hart1995'), { tree_rev: 1 });
  const parent = m6ConnectionTree('~4');
  const mounted = mapCoordinate('foreign-mount', '~4~1/1', 'root-~4~1', 'direct', {
    home_address: book.root, card_id: book.coordinates[0].card_id, is_filing: false,
  });
  const child = m6ConnectionTree('~4~1', parent, 1, 'human', [mounted]);
  const sibling = m6ConnectionTree('~4~2', parent, 2);
  const zeroChild = m6ConnectionTree('0~1', zero, 1);
  const oneChild = m6ConnectionTree('1~1', one, 1), oneSibling = m6ConnectionTree('1~2', one, 2);
  const bookChild = m6ConnectionTree('Hart1995~1', book, 1), bookSibling = m6ConnectionTree('Hart1995~2', book, 2);
  const trees = [zero, one, book, parent, zeroChild, oneChild, oneSibling, bookChild, bookSibling];
  let revision = 1;
  const stamp = () => ({ archive_id: 'm6-families', archive_revision: revision,
    content_revision: revision, reset_gen: 0, connection_list_writes: revision });
  const overview = () => ({ ...integrationOverview(revision, ...trees), ...stamp() });
  const dom = integrationPage(({ endpoint, query, body }) => {
    switch (endpoint) {
      case 'overview': return frontendResponse(overview());
      case 'connection':
        assert.equal(body.tool, 'list_connection_trees');
        return frontendResponse({ ...stamp(), trees: trees.filter((tree) => tree.role === 'connection') });
      case 'spreads': return frontendResponse({ current: null, spreads: [] });
      case 'tree': {
        const tree = trees.find((entry) => entry.tree === query.get('id'));
        assert.ok(tree);
        return frontendResponse({ ...tree, ...stamp() });
      }
      case 'card': {
        const at = query.get('at');
        const home = trees.find((tree) => tree.coordinates.some((row) => row.is_filing && row.home_address === at));
        assert.ok(home);
        const places = trees.flatMap((tree) => tree.coordinates.filter((row) => row.home_address === at)
          .map((row) => m6Place(tree, row)));
        return frontendResponse(integrationCard(at, home.tree, revision, { ...stamp(),
          card_id: places.find((row) => row.is_filing).card_id, places,
        }));
      }
      case 'delete':
        if (!body.confirm) return frontendResponse({ confirm: 'del', lines: [], plan_hash: body.at });
        assert.equal(body.plan_hash, body.at);
        const index = trees.findIndex((tree) => tree.root === body.at);
        assert.ok(index >= 0);
        trees.splice(index, 1);
        revision++;
        return frontendResponse({ deleted: 1 });
      default: throw new Error('Unexpected family request: ' + endpoint);
    }
  }, {
    bindings: ', deleteTree, parentTreeContext',
    setup: 'renderStage = () => renderSubtreeSwitcher(parentTreeContext()); confirmPlan = async () => true;',
  });
  const { state, refresh, deleteTree, parentTreeContext, CONN } = dom.page;
  dom.catalog(overview());
  await dom.go(CONN.treeHash(parent.tree));
  await refresh();
  const switcher = dom.element('#subtree-switcher');
  const active = () => switcher.querySelector('.subtree-tab[aria-current="location"]')?.dataset.tree;
  const parentTab = () => switcher.querySelector('.subtree-tab.parent');
  const checkFamily = (tree, key, label) => !switcher.hidden && active() === key
    && parentTab()?.dataset.treeId === tree.tree_id
    && parentTab()?.querySelector('.subtree-title')?.textContent === label;
  const checks = {
    'an empty standalone Connection hides the switcher': state.conn?.tree.tree === '~4' && switcher.hidden,
  };
  trees.push(child, sibling);
  revision++;
  await refresh();
  const add = switcher.querySelector('button.add');
  checks['a standalone Connection with children shows a named parent tab, numbered children and an enabled plus'] =
    checkFamily(parent, '~4', 'Connection ~4') && add?.disabled === false
    && add?.getAttribute('aria-label') === 'New subtree of ~4'
    && switcher.querySelectorAll('.subtree-tab').map((tab) => tab.dataset.tree).join() === '~4,~4~1,~4~2'
    && switcher.querySelector('[data-tree="~4~1"]').querySelector('.st-num').textContent === '~1';
  await dom.go(CONN.treeHash(child.tree));
  await dom.go(CONN.stationHash(mounted.coord_id));
  checks['a foreign Card mounted in ~4~1 keeps the switcher on the ~4 family'] =
    state.card?.address === book.root && state.conn?.stationId === mounted.coord_id
    && parentTreeContext()?.key === '~4' && checkFamily(parent, child.tree, 'Connection ~4');

  const cardHash = (tree) => '#/card/' + encodeURIComponent(tree.root);
  await dom.go(cardHash(zero));
  checks['Topic zero has a parent tab at 0/0'] =
    parentTreeContext()?.root === '0/0' && checkFamily(zero, '0', 'Topic 0');
  await dom.go(CONN.treeHash(zeroChild.tree));
  checks['0~1 keeps its Topic zero parent'] = checkFamily(zero, '0~1', 'Topic 0')
    && parentTreeContext()?.key === '0' && parentTreeContext()?.root === '0/0';
  await dom.go(cardHash(book));
  checks['the Literature root has its own parent tab'] = checkFamily(book, 'Hart1995', 'Literature Hart1995');

  for (const [tree, selected, other, fallback, label] of [
    [parent, child, sibling, CONN.treeHash('~4'), 'Connection ~4'],
    [one, oneChild, oneSibling, cardHash(one), 'Topic 1'],
    [book, bookChild, bookSibling, cardHash(book), 'Literature Hart1995'],
  ]) {
    await dom.go(CONN.treeHash(selected.tree));
    assert.ok(checkFamily(tree, selected.tree, label));
    const hash = dom.location.hash;
    await deleteTree(other);
    checks[label + ' keeps its selected child when a sibling is deleted'] =
      dom.location.hash === hash && state.conn?.tree.tree_id === selected.tree_id
      && checkFamily(tree, selected.tree, label) && !switcher.querySelector('[data-tree="' + other.tree + '"]');
    await deleteTree(selected);
    await new Promise(setImmediate);
    const fallbackHash = dom.location.hash;
    if (fallbackHash === fallback) await dom.page.route();
    checks[label + ' returns to its parent root when the selected child is deleted'] =
      fallbackHash === fallback && state.tree?.tree_id === tree.tree_id
      && state.card?.address === tree.root && switcher.hidden;
  }
  return checks;
})()"#);
}

#[test]
fn m6_cabinet_nests_same_workspace_and_shows_cross_workspace_child() {
    check_frontend(r#"await (async () => {
  const topic = integrationTree('0', 1);
  const book = integrationTree('Hart1995', 1);
  const parent = m6ConnectionTree('~4');
  const agentTopic = integrationTree('1', 1, [], { kind: 'topic', role: 'topic', root: '1/0', workspace: 'agent' });
  const trees = [parent, m6ConnectionTree('0~1', topic, 1), m6ConnectionTree('Hart1995~1', book, 1),
    m6ConnectionTree('~4~1', parent, 1), m6ConnectionTree('~4~2', parent, 2, 'agent'),
    m6ConnectionTree('1~1', agentTopic, 1, 'agent'), m6ConnectionTree('1~2', agentTopic, 2)];
  const overview = { ...integrationOverview(1, topic, book, agentTopic, ...trees), connection_list_writes: 1 };
  const dom = integrationPage(({ endpoint, body }) => {
    if (endpoint === 'connection') {
      assert.equal(body.tool, 'list_connection_trees');
      return frontendResponse({ trees, connection_list_writes: 1 });
    }
    if (endpoint === 'spreads') return frontendResponse({ current: null, spreads: [] });
    throw new Error('Unexpected Cabinet request: ' + endpoint);
  }, { cabinet: true, bindings: ', renderRail, setWorkspace' });
  const { state, refresh, renderRail, setWorkspace } = dom.page;
  state.navigation = { pending: false };
  await refresh(overview);
  const drawers = (zone) => dom.element('#' + zone + '-drawers');
  const row = (zone, root) => drawers(zone).querySelector('[data-shelved="drawer:' + root + '"]');
  const pill = (node) => node?.querySelector('.subtree-count')?.textContent;
  const nests = (zone, root, key) => {
    const box = drawers(zone);
    const parentRow = row(zone, root);
    const childRow = box.querySelector('.subdrawer[data-subtree="' + key + '"]');
    return !!parentRow && !!childRow && box.children.indexOf(childRow) === box.children.indexOf(parentRow) + 1;
  };
  const checks = {
    'human Topic and Literature drawers put their same-workspace children below the parent':
      nests('topic', '0/0', '0~1') && pill(row('topic', '0/0')) === '1 sub'
      && nests('literature', 'Hart1995', 'Hart1995~1') && pill(row('literature', 'Hart1995')) === '1 sub',
    'the human Connection drawer nests its human child and counts both children':
      nests('connection', '~4', '~4~1') && pill(row('connection', '~4')) === '2 sub'
      && !drawers('connection').querySelector('[data-subtree="~4~2"],[data-tree="~4~2"]'),
    'a human child of the agent Topic is a flat human Connection drawer':
      row('connection', '1~2')?.parentElement === drawers('connection')
      && !drawers('topic').querySelector('[data-subtree="1~2"]'),
  };
  setWorkspace('agent');
  renderRail();
  checks['the agent Cabinet shows the cross-workspace child as a flat Connection drawer'] =
    row('connection', '~4~2')?.parentElement === drawers('connection')
    && !row('connection', '~4') && !drawers('connection').querySelector('.subdrawer[data-subtree="~4~2"]');
  checks['the agent Topic counts its child in each Workspace and nests only its own'] =
    pill(row('topic', '1/0')) === '2 sub' && nests('topic', '1/0', '1~1')
    && !drawers('topic').querySelector('[data-subtree="1~2"]') && !row('connection', '1~2');
  return checks;
})()"#);
}

#[test]
fn m6_switcher_stays_visible_and_interactive_during_listing_refresh() {
    check_frontend(r#"await (async () => {
  const parent = m6ConnectionTree('~4');
  const child = m6ConnectionTree('~4~1', parent, 1), sibling = m6ConnectionTree('~4~2', parent, 2);
  const trees = [parent, child];
  let connectionListWrites = 1, resetGen = 0;
  const stamp = () => ({ archive_id: 'm6-switcher', reset_gen: resetGen,
    connection_list_writes: connectionListWrites });
  const overview = () => ({ ...integrationOverview(10, ...trees), content_revision: 10, ...stamp() });
  const opened = [];
  let reply = deferredResponse();
  const dom = integrationPage(({ endpoint, body }) => {
    if (endpoint === 'overview') return frontendResponse(overview());
    if (endpoint === 'connection') {
      assert.equal(body.tool, 'list_connection_trees');
      return reply.promise;
    }
    if (endpoint === 'spreads') return frontendResponse({ current: null, spreads: [] });
    throw new Error('Unexpected switcher request: ' + endpoint);
  }, {
    bindings: ', prepareTree, setMapTree, watchForChanges, forgetConnectionTree',
    globals: { recordDialog: (key, workspace) => opened.push([key, workspace]) },
    setup: 'renderStage = () => renderSubtreeSwitcher(parentTreeContext()); '
      + 'newTreeDialog = async (parent, workspace) => { recordDialog(parent.key, workspace); return null; };',
  });
  const { state, refresh, prepareTree, setMapTree, renderStage, watchForChanges, forgetConnectionTree } = dom.page;
  dom.catalog(overview());
  state.navigation = { pending: false };
  setMapTree(prepareTree(child));
  const switcher = dom.element('#subtree-switcher');
  const add = () => switcher.querySelector('button.add');
  const strip = () => switcher.querySelector('.subtree-tabs');
  const tabs = () => switcher.querySelectorAll('.subtree-tab').map((tab) => tab.dataset.tree).join();
  const read = refresh(overview());
  renderStage();
  const incompleteBoot = !switcher.hidden && add()?.disabled === true && state.connListing === null;
  add()?.emit('click');
  const bootBlocksDialog = opened.length === 0;
  reply.resolve(frontendResponse({ ...stamp(), trees }));
  await read;
  const warm = state.connListing, warmStrip = strip(), warmAdd = add();
  assert.ok(warm && warmStrip && warmAdd && !warmAdd.disabled);

  reply = deferredResponse();
  trees.push(sibling);
  connectionListWrites++;
  const before = dom.requests.length;
  const poll = watchForChanges();
  await new Promise(setImmediate);
  renderStage();
  const heldRefresh = dom.requests.slice(before).some(({ body }) => body?.tool === 'list_connection_trees')
    && state.overview.connection_list_writes === 2 && state.connListing === warm
    && !switcher.hidden && strip() === warmStrip && add() === warmAdd
    && tabs() === '~4,~4~1' && !warmAdd.disabled;
  warmAdd.emit('click');
  const interactive = opened.length === 1 && opened[0].join() === '~4,human';
  reply.resolve(frontendResponse({ ...stamp(), trees }));
  await poll;
  const fresh = state.connListing?.connectionListWrites === 2 && tabs() === '~4,~4~1,~4~2' && add()?.disabled === false;

  reply = deferredResponse();
  resetGen++;
  const reset = watchForChanges();
  await new Promise(setImmediate);
  setMapTree(prepareTree(child));
  renderStage();
  const resetBlocks = state.connListing === null && !switcher.hidden && add()?.disabled === true;
  add()?.emit('click');
  const resetBlocksDialog = opened.length === 1;
  reply.resolve(frontendResponse({ ...stamp(), trees }));
  await reset;
  const resetRestores = state.connListing?.resetGen === 1 && add()?.disabled === false;
  forgetConnectionTree(parent.tree_id);
  const removedParentBlocks = !switcher.hidden && add()?.disabled === true;
  add()?.emit('click');
  return {
    'incomplete boot disables the new subtree action until the initial listing arrives': incompleteBoot && bootBlocksDialog,
    'same-generation refresh preserves the previous tabs and the plus opens the dialog': heldRefresh && interactive,
    'the completed refresh shows the new child and keeps the plus enabled': fresh,
    'archive reset disables the plus until the new generation has a complete listing':
      resetBlocks && resetBlocksDialog && resetRestores,
    'a deleted parent disables the plus even with a complete listing': removedParentBlocks && opened.length === 1,
  };
})()"#);
}

#[test]
fn m6_selective_watch_for_changes_avoids_unrelated_refetches() {
    check_frontend(r#"await (async () => {
  const selected = integrationTree('B', 1, mapBookRows(), { tree_rev: 1 });
  const unrelated = integrationTree('Other', 1, [mapCoordinate('other-root', 'Other', null, 'root')], { tree_rev: 1 });
  const child = m6ConnectionTree('B~1', selected, 1);
  const archiveStamp = { archive_id: 'm6-poll', reset_gen: 0, connection_list_writes: 1,
    appearance_writes: 2, spread_writes: 3 };
  let revision = 1;
  const stamp = () => ({ ...archiveStamp, archive_revision: revision, content_revision: revision });
  const overview = () => ({ ...integrationOverview(revision, selected, unrelated, child), ...stamp(), styles: {} });
  const dom = integrationPage(({ endpoint, body, query }) => {
    switch (endpoint) {
      case 'overview': return frontendResponse(overview());
      case 'connection':
        assert.equal(body.tool, 'list_connection_trees');
        return frontendResponse({ ...stamp(), trees: [child] });
      case 'styles':
        assert.equal(query.get('bindings'), '1');
        return frontendResponse({ ...stamp(), styles: {}, card_styles: {}, tree_styles: {} });
      case 'spreads': return frontendResponse({ current: 'kept', spreads: [{ id: 'kept', name: 'Kept', cards: [] }] });
      case 'tree':
        assert.equal(query.get('id'), selected.tree);
        return frontendResponse({ ...selected, ...stamp() });
      case 'card': {
        assert.equal(query.get('at'), selected.root);
        const row = selected.coordinates[0];
        return frontendResponse(integrationCard(selected.root, selected.tree, revision, { ...stamp(),
          title: selected.title, card_id: row.card_id, places: [m6Place(selected, row)],
        }));
      }
      default: throw new Error('Unexpected selective poll request: ' + endpoint);
    }
  }, { bindings: ', appearance, spreads, watchForChanges' });
  const { state, refresh, appearance, spreads, watchForChanges } = dom.page;
  dom.catalog(overview());
  await dom.go('#/card/B');
  await refresh();
  const { connListing, tree, card } = state;
  const bindings = appearance.cardBindings, spread = spreads.now();
  assert.ok(connListing?.trees.length === 1 && tree?.tree_id === selected.tree_id && card?.address === selected.root
    && appearance.bindingsComplete && appearance.bindingResetGen === 0 && appearance.appearanceWrites === 2
    && state.spreadWrites === 3 && spread?.name === 'Kept');

  let before = dom.requests.length;
  revision++;
  unrelated.tree_rev++;
  await watchForChanges();
  const pollReads = dom.requests.slice(before).map(({ path }) => path);
  const keptWarm = state.contentRevision === 2 && state.overviewTreesById.get(unrelated.tree_id)?.tree_rev === 2
    && state.connListing === connListing && state.tree === tree && state.card === card
    && appearance.bindingsComplete && appearance.cardBindings === bindings && appearance.appearanceWrites === 2
    && state.spreadWrites === 3 && spreads.now() === spread;

  before = dom.requests.length;
  revision++;
  selected.tree_rev++;
  selected.title = 'Updated book';
  await watchForChanges();
  return {
    'an unrelated content edit polls only the overview': pollReads.join() === '/api/overview',
    'the poll accepts the unrelated tree revision and keeps the listing, reader, bindings and Spread warm': keptWarm,
    'a selected tree edit rereads its Card and Tree using the same warm listing':
      dom.requests.slice(before).map(({ path }) => path).join() === '/api/overview,/api/card?at=B&places=1,/api/tree?id=B'
      && state.tree?.tree_rev === 2 && state.card?.title === 'Updated book' && state.connListing === connListing,
  };
})()"#);
}

/// This module's parent source, so a test can pin how a request is handled.
const GUI_SOURCE: &str = include_str!("../gui.rs");

/// The n-th Side label, 1 = a, 27 = aa (the archive's order).
fn label(mut n: usize) -> String {
    let mut s = String::new();
    while n > 0 {
        n -= 1;
        s.insert(0, (b'a' + (n % 26) as u8) as char);
        n /= 26;
    }
    s
}
