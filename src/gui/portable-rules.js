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

  const SVG_NUMBER = /[+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?/;
  const SVG_SCALAR = new RegExp('^' + SVG_NUMBER.source + '(?![\\s\\S])');
  const svgNumber = (value) => SVG_SCALAR.test(value) && Number.isFinite(Number(value));
  const trimSvg = (value) => value.replace(/^[ \t\r\n]+|[ \t\r\n]+$/g, '');
  const svgNumbers = (value) => trimSvg(value).split(/[ \t\r\n]*,[ \t\r\n]*|[ \t\r\n]+/);

  function svgNumberText(value) {
    const number = Number(value);
    const magnitude = Math.abs(number);
    const plain = magnitude >= 1e-6 && magnitude < 1e9;
    if (number === 0 || (plain && Number.isInteger(number))) return String(number);

    const [significand, exponentText] = magnitude.toExponential().split('e');
    const exponent = Number(exponentText);
    const sign = number < 0 ? '-' : '';
    const digits = significand.replace('.', '');
    const power = exponent - digits.length + 1;

    // JavaScript chooses the even decimal on a tie. Rust chooses the larger magnitude.
    // Below 10^-24, the power of five already exceeds the midpoint numerator.
    if (/[02468]$/.test(digits) && power >= -24) {
      const coefficient = BigInt(digits);
      const midpoint = 2n * coefficient + 1n;
      let tied;
      if (power > 0) {
        tied = Number.isInteger(magnitude) && 2n * BigInt(magnitude) === midpoint * 10n ** BigInt(power);
      } else {
        const divisor = 5n ** BigInt(-power);
        const numerator = midpoint / divisor;
        tied = midpoint % divisor === 0n && numerator <= BigInt(Number.MAX_SAFE_INTEGER)
          && magnitude === Number(numerator) * 2 ** (power - 1);
      }
      if (tied) {
        const upper = String(coefficient + 1n);
        const mantissa = upper.length === 1 ? upper : upper[0] + '.' + upper.slice(1);
        const rounded = mantissa + 'e' + exponent;
        if (Number(rounded) === magnitude) {
          if (!plain) return sign + rounded;
          const point = exponent + 1;
          const decimal = point > 0 ? upper.slice(0, point) + '.' + upper.slice(point)
            : '0.' + '0'.repeat(-point) + upper;
          return sign + decimal;
        }
      }
    }
    return plain ? String(number) : sign + significand + 'e' + exponent;
  }
  const SVG_GEOMETRY = {
    path: ['d'],
    circle: ['cx', 'cy', 'r'],
    rect: ['x', 'y', 'width', 'height', 'rx', 'ry'],
    line: ['x1', 'y1', 'x2', 'y2'],
    polyline: ['points'],
    polygon: ['points'],
  };
  const SVG_ARITY = { M: 2, L: 2, H: 1, V: 1, C: 6, S: 4, Q: 4, T: 2, A: 7, Z: 0 };

  const SVG_NAMED_COLORS = new Set(`aliceblue antiquewhite aqua aquamarine azure beige bisque black blanchedalmond
    blue blueviolet brown burlywood cadetblue chartreuse chocolate coral cornflowerblue cornsilk
    crimson cyan darkblue darkcyan darkgoldenrod darkgray darkgreen darkgrey darkkhaki darkmagenta
    darkolivegreen darkorange darkorchid darkred darksalmon darkseagreen darkslateblue darkslategray
    darkslategrey darkturquoise darkviolet deeppink deepskyblue dimgray dimgrey dodgerblue firebrick
    floralwhite forestgreen fuchsia gainsboro ghostwhite gold goldenrod gray green greenyellow grey
    honeydew hotpink indianred indigo ivory khaki lavender lavenderblush lawngreen lemonchiffon
    lightblue lightcoral lightcyan lightgoldenrodyellow lightgray lightgreen lightgrey lightpink
    lightsalmon lightseagreen lightskyblue lightslategray lightslategrey lightsteelblue lightyellow
    lime limegreen linen magenta maroon mediumaquamarine mediumblue mediumorchid mediumpurple
    mediumseagreen mediumslateblue mediumspringgreen mediumturquoise mediumvioletred midnightblue
    mintcream mistyrose moccasin navajowhite navy oldlace olive olivedrab orange orangered orchid
    palegoldenrod palegreen paleturquoise palevioletred papayawhip peachpuff peru pink plum
    powderblue purple rebeccapurple red rosybrown royalblue saddlebrown salmon sandybrown seagreen
    seashell sienna silver skyblue slateblue slategray slategrey snow springgreen steelblue tan teal
    thistle tomato turquoise violet wheat white whitesmoke yellow yellowgreen`.split(/\s+/));

  const svgPaint = (value) => {
    if (/[^#a-z0-9]/i.test(value)) return null;
    const color = value.toLowerCase();
    if (color === 'none' || color === 'transparent') return 'none';
    if (color === 'currentcolor' || /^#(?:[\da-f]{3}|[\da-f]{6})$/.test(color) || SVG_NAMED_COLORS.has(color)) return 'currentColor';
    return null;
  };

  function safePathData(raw) {
    const number = new RegExp(SVG_NUMBER.source, 'y');
    const input = trimSvg(raw);
    if (!/^[Mm]/.test(input)) return null;
    const output = [];
    let at = 0;
    let repeat = '';
    let count = 0;
    while (at < input.length) {
      const explicit = /^[a-z]/i.test(input[at]);
      const command = explicit ? input[at++] : repeat;
      const kind = command.toUpperCase();
      const arity = SVG_ARITY[kind];
      if (arity === undefined || ++count > 256) return null;
      output.push(command);
      for (let i = 0; i < arity; i++) {
        const separator = explicit && i === 0 ? /^[ \t\r\n]*/ : /^[ \t\r\n]*,?[ \t\r\n]*/;
        at += input.slice(at).match(separator)[0].length;
        if (kind === 'A' && (i === 3 || i === 4)) {
          if (input[at] !== '0' && input[at] !== '1') return null;
          output.push(input[at++]);
        } else {
          number.lastIndex = at;
          const match = number.exec(input);
          if (!match || !svgNumber(match[0]) || (kind === 'A' && i < 2 && Number(match[0]) < 0)) return null;
          output.push(svgNumberText(match[0]));
          at = number.lastIndex;
        }
      }
      repeat = command === 'M' ? 'L' : command === 'm' ? 'l' : kind === 'Z' ? '' : command;
      at += input.slice(at).match(/^[ \t\r\n]*/)[0].length;
    }
    return output.join(' ');
  }

  function svgAttributes(source) {
    source = source.replace(/[ \t\r\n]+$/, '');
    const attrs = new Map();
    const attr = /[ \t\r\n]+([a-zA-Z][a-zA-Z0-9-]*)[ \t\r\n]*=[ \t\r\n]*(?:"([^"]*)"|'([^']*)')/y;
    let at = 0;
    while (at < source.length) {
      attr.lastIndex = at;
      const match = attr.exec(source);
      if (!match || attrs.has(match[1])) return null;
      attrs.set(match[1], match[2] ?? match[3]);
      at = attr.lastIndex;
    }
    return attrs;
  }

  function canonicalSvgAttr(tag, name, value) {
    if (name === 'fill' || name === 'stroke') return svgPaint(value);
    if (name === 'fill-rule') return ['nonzero', 'evenodd'].includes(value) ? value : null;
    if (name === 'stroke-linecap') return ['butt', 'round', 'square'].includes(value) ? value : null;
    if (name === 'stroke-linejoin') return ['miter', 'round', 'bevel'].includes(value) ? value : null;
    if (name === 'opacity') return svgNumber(value) && Number(value) >= 0 && Number(value) <= 1 ? svgNumberText(value) : null;
    if (name === 'stroke-width') return svgNumber(value) && Number(value) >= 0 ? svgNumberText(value) : null;
    if (!SVG_GEOMETRY[tag]?.includes(name)) return null;
    if (name === 'd') return safePathData(value);
    if (name === 'points') {
      const points = svgNumbers(value);
      return points.length >= 4 && points.length % 2 === 0 && points.every(svgNumber)
        ? points.map(svgNumberText).join(' ') : null;
    }
    return svgNumber(value) && (!['width', 'height', 'r', 'rx', 'ry'].includes(name) || Number(value) >= 0)
      ? svgNumberText(value) : null;
  }

  function shapeMarkup(tag, attrs, defaultFill = false) {
    let markup = '';
    const normalized = new Map();
    for (const [name, raw] of attrs) {
      const value = trimSvg(raw);
      if (tag === 'svg') {
        if (name === 'viewBox' || (name === 'xmlns' && raw === 'http://www.w3.org/2000/svg')) {
          markup += ` ${name}="${value}"`;
          continue;
        }
        if (name === 'width' || name === 'height') {
          const size = value.replace(/px$/, '');
          if (!svgNumber(size) || Number(size) < 0) return null;
          continue;
        }
      }
      const safe = canonicalSvgAttr(tag, name, value);
      if (safe === null) return null;
      normalized.set(name, safe);
      const paint = name === 'fill' || name === 'stroke';
      markup += ` ${name}="${paint ? safe : value}"`;
    }
    if (defaultFill && !attrs.has('stroke') && !attrs.has('fill')) normalized.set('fill', 'currentColor');
    const canonical = [...normalized.keys()].sort().map((name) => ` ${name}="${normalized.get(name)}"`).join('');
    return { markup, canonical };
  }

  /** Validate the complete fragment and keep only the allowed geometry and monochrome paint. */
  function safeStyleSvg(raw) {
    const encoder = new TextEncoder();
    if (typeof raw !== 'string' || encoder.encode(raw).length > 16 * 1024 || /<!|<\?|&/.test(raw)) return null;
    const root = /^<svg([ \t\r\n][^<>]*)>([\s\S]*)<\/svg[ \t\r\n]*>(?![\s\S])/.exec(trimSvg(raw));
    if (!root) return null;
    const attrs = svgAttributes(root[1]);
    if (!attrs?.has('viewBox')) return null;
    const box = svgNumbers(attrs.get('viewBox'));
    if (box.length !== 4 || !box.every(svgNumber) || Number(box[2]) <= 0 || Number(box[3]) <= 0) return null;
    const rootAttrs = shapeMarkup('svg', attrs);
    if (rootAttrs === null) return null;
    const rootPaint = attrs.has('fill') || attrs.has('stroke');
    let svg = `<svg${rootAttrs.markup}>`;
    let canonical = `<svg viewBox="${box.map(svgNumberText).join(' ')}"${rootAttrs.canonical}>`;
    const children = root[2].replace(/^[ \t\r\n]+/, '');
    const shape = /<(path|circle|rect|line|polyline|polygon)(?=[ \t\r\n/>])([^<>]*?)(?:\/>|>[ \t\r\n]*<\/\1[ \t\r\n]*>)[ \t\r\n]*/y;
    let at = 0;
    let count = 0;
    while (at < children.length) {
      shape.lastIndex = at;
      const match = shape.exec(children);
      if (!match || ++count > 16) return null;
      const geometry = svgAttributes(match[2]);
      if (!geometry) return null;
      const tag = match[1];
      const required = tag === 'path' ? 'd' : ['polyline', 'polygon'].includes(tag) ? 'points' : null;
      if (required && !geometry.has(required)) return null;
      const shapeAttrs = shapeMarkup(tag, geometry, !rootPaint);
      if (shapeAttrs === null) return null;
      svg += `<${tag}${shapeAttrs.markup}/>`;
      canonical += `<${tag}${shapeAttrs.canonical}/>`;
      at = shape.lastIndex;
    }
    svg += '</svg>';
    canonical += '</svg>';
    if (!count || encoder.encode(canonical).length > 4096) return null;
    // Retain the portable projection's formatting when it fits within the same limit.
    return encoder.encode(svg).length <= 4096 ? svg : canonical;
  }

  const record = (value) => value && typeof value === 'object' && !Array.isArray(value);
  const hexColor = (value) => typeof value === 'string' && /^#[0-9a-f]{6}$/i.test(value) ? value.toLowerCase() : null;

  function readAppearance(data, warnings) {
    const raw = data.appearance;
    const entries = (value, field) => {
      if (value == null) return [];
      if (record(value)) return Object.entries(value);
      warnings.push(`Ignored malformed ${field}.`);
      return [];
    };
    const styles = new Map();
    const anonymousStyles = new Map();
    function readStyle(entry, id, context) {
      if (!record(entry)) {
        warnings.push(`Ignored malformed style in ${context}.`);
        return null;
      }
      const decoration = (field, validate) => {
        const value = entry[field];
        if (value == null) return null;
        const safe = validate(value);
        if (safe === null) warnings.push(`Ignored invalid ${field} in style "${id ?? context}".`);
        return safe;
      };
      const fill = decoration('fill', hexColor);
      const edge = decoration('edge', hexColor);
      const svg = decoration('svg', safeStyleSvg);
      // A rejected SVG must not turn a tinted seal into a Card surface.
      if (entry.svg != null && svg === null) return null;
      return {
        id, name: decoration('name', (value) => typeof value === 'string' && value.trim() ? value : null) ?? id,
        fill, edge, svg,
      };
    }
    if (raw != null && !record(raw)) warnings.push('Ignored malformed appearance data.');
    for (const dictionary of [data.styles, data.connection_tree?.styles, raw?.styles]) {
      for (const [id, entry] of entries(dictionary, 'style dictionary')) {
        const style = readStyle(entry, id, `"${id}"`);
        if (style) styles.set(id, style);
        else styles.delete(id);
      }
    }
    function resolveStyle(entry, context, fallbackId) {
      if (record(entry)) {
        const inlineId = entry.style_id ?? entry.id ?? fallbackId;
        const style = readStyle(entry, typeof inlineId === 'string' ? inlineId : null, context);
        if (!style) return null;
        if (style.id == null) {
          const key = JSON.stringify(style);
          if (anonymousStyles.has(key)) return anonymousStyles.get(key);
          let index = anonymousStyles.size + 1;
          while (styles.has(`portable-inline-${index}`)) index++;
          style.id = `portable-inline-${index}`;
          style.name ??= style.id;
          anonymousStyles.set(key, style);
        }
        if (!styles.has(style.id)) styles.set(style.id, style);
        return styles.get(style.id);
      }
      if (entry == null) return null;
      if (typeof entry === 'string' && styles.has(entry)) return styles.get(entry);
      warnings.push(`Ignored unknown style reference in ${context}.`);
      return null;
    }
    function resolveStyles(values, context, idsOnly = false) {
      const resolved = new Map();
      for (const value of values) {
        if (idsOnly && typeof value !== 'string') {
          warnings.push(`Ignored invalid style ID in ${context}.`);
          continue;
        }
        const style = resolveStyle(value, context);
        if (style) resolved.set(style.id, style);
      }
      return [...resolved.keys()].sort().map((id) => resolved.get(id));
    }
    const cardStyles = new Map();
    // Version 1 used a single reference or inline style. Version 2 uses reference arrays.
    for (const [key, entry] of entries(raw?.card_styles, 'Card styles')) {
      const idsOnly = Array.isArray(entry);
      cardStyles.set(key, resolveStyles(idsOnly ? entry : [entry], `Card styles "${key}"`, idsOnly));
    }
    const treeStyles = new Map();
    for (const [key, entry] of entries(raw?.tree_styles, 'Tree styles')) {
      const style = resolveStyle(entry, `Tree styles "${key}"`);
      if (style) treeStyles.set(key, style);
    }
    const treeHues = new Map();
    for (const [key, hue] of entries(raw?.tree_hues, 'Tree hues')) {
      if (Number.isFinite(hue) && hue >= 0 && hue <= 360) treeHues.set(key, hue);
      else warnings.push(`Ignored invalid hue in Tree "${key}".`);
    }
    const rows = new Map();
    for (const row of [data.tree, data.connection_tree, ...data.cards, ...(packageStations(data) || [])]) {
      if (!record(row) || rows.has(row)) continue;
      const context = row.coord ?? row.address ?? data.tree.id;
      const cardContext = `Card "${context}"`;
      const isTree = row === data.tree || row === data.connection_tree;
      const explicitIds = Array.isArray(row.style_ids);
      let resolvedStyles;
      if (explicitIds) resolvedStyles = resolveStyles(row.style_ids, cardContext, true);
      else if (!isTree && Array.isArray(row.styles)) resolvedStyles = resolveStyles(row.styles, cardContext);
      else if (!isTree && (row.style != null || row.style_id != null)) {
        const style = resolveStyle(row.style ?? row.style_id, cardContext, row.style_id);
        if (style) resolvedStyles = [style];
        else if (record(row.style) && row.style.svg != null) resolvedStyles = [];
      }
      rows.set(row, {
        resolvedStyles, explicitIds,
        treeStyle: resolveStyle(row.tree_style ?? row.tree_style_id ?? (isTree ? row.style_id : null),
          `Tree for "${context}"`, row.tree_style_id),
      });
    }
    const hostStyle = rows.get(data.connection_tree)?.treeStyle ?? rows.get(data.tree)?.treeStyle;
    if (hostStyle) {
      treeStyles.set(data.tree.id, hostStyle);
      if (data.tree.tree_id) treeStyles.set(data.tree.tree_id, hostStyle);
    }
    return { styles, rows, cardStyles, treeStyles, treeHues, v2: Number(raw?.version ?? 1) >= 2 };
  }

  const CONNECTION_ADDRESS =
    /^(?<handle>(?:(?<key>[A-Za-z][A-Za-z0-9_-]{0,127})|(?<topic>0|[1-9]\d*)|~(?<parent>[1-9]\d*))?~(?<tree>[1-9]\d*))(?:#(?<card>[1-9]\d*)|\/(?<path>0|[1-9]\d*(?:\|(?:[1-9]\d*|[a-z]+))*))?$/;
  const RESERVED_KEY = /^(?:CON|PRN|AUX|NUL|COM[1-9]|LPT[1-9])$/i;
  const MAX_I64 = 9223372036854775807n;
  const withoutVariant = (address) => String(address ?? '').split('|', 1)[0];

  function connectionAddress(address) {
    const parts = CONNECTION_ADDRESS.exec(address)?.groups;
    if (!parts || RESERVED_KEY.test(parts.key ?? '')) return null;
    for (const number of [parts.topic, parts.parent, parts.tree, parts.card]) {
      if (number !== undefined && BigInt(number) > MAX_I64) return null;
    }
    return parts;
  }

  const treeKey = (address) => {
    const text = String(address ?? '');
    const key = text.split('/', 1)[0];
    return connectionAddress(text)?.handle ?? (key.includes('~') ? text : withoutVariant(key));
  };
  const role = (address) => connectionAddress(address) ? 'connection' : /^\d+(?:\/|$)/.test(withoutVariant(address)) ? 'topic' : 'literature';
  const missingStation = (station) => (station.status ?? station.state) === 'missing';
  const packageStations = (data) => data.coordinates ?? data.connection_tree?.stations;

  function treeAppearance(appearance, key, id, homeRole, preferredStyle, hue) {
    const treeStyle = preferredStyle ?? appearance.treeStyles.get(id) ?? appearance.treeStyles.get(key) ?? null;
    return {
      home_tree_key: key || null,
      home_tree_id: id ?? null,
      home_role: homeRole,
      home_hue: hue ?? appearance.treeHues.get(id) ?? appearance.treeHues.get(key) ?? null,
      tree_style_id: treeStyle?.id ?? null,
      can_style_tree: false,
    };
  }

  function cardAppearance(appearance, meta, card, station) {
    const address = station?.address ?? card?.address;
    const key = station?.home_tree_key || card?.home_tree_key;
    const home = key || treeKey(address);
    const id = station?.home_tree_id || card?.home_tree_id || (home === meta.id ? meta.tree_id : null);
    const homeRole = station?.home_role || card?.home_role || role(key || address);
    const row = appearance.rows.get(station);
    const authored = appearance.rows.get(card);
    const dictEntry = appearance.cardStyles.get(card?.card_id)
      ?? appearance.cardStyles.get(station?.card_id)
      ?? appearance.cardStyles.get(address);
    const styles = (row?.explicitIds ? row.resolvedStyles : undefined)
      ?? (authored?.explicitIds ? authored.resolvedStyles : undefined)
      ?? (appearance.v2 ? dictEntry : undefined)
      ?? row?.resolvedStyles ?? authored?.resolvedStyles ?? dictEntry ?? [];
    return {
      ...treeAppearance(appearance, home, id, homeRole, row?.treeStyle ?? authored?.treeStyle, station?.home_hue ?? card?.home_hue),
      style_ids: styles.map((style) => style.id),
      can_style_card: false,
    };
  }

  function addToBucket(map, key, value) {
    if (!map.has(key)) map.set(key, []);
    map.get(key).push(value);
  }

  /** Everything the routes read, made once when an export opens. */
  function open(data) {
    const warnings = [];
    const appearance = readAppearance(data, warnings);
    const byAddress = new Map(data.cards.map((card) => [card.address, card]));
    const homeStations = new Map();
    for (const station of packageStations(data) || []) {
      if (!missingStation(station) && (!homeStations.has(station.address) || station.home_tree_key)) {
        homeStations.set(station.address, station);
      }
    }
    const outside = new Map((data.outside || []).map((row) => [row.address, row]));
    const direct = new Map();
    const sides = new Map();
    const refers = new Map();
    const uses = new Map();
    for (const card of data.cards) {
      if (card.edge === 'side') addToBucket(sides, card.parent, card.address);
      else if (card.edge === 'direct') direct.set(card.parent, card.address);
      const terms = new Set(card.term_use_targets || []);
      const mixed = new Set(card.ordinary_and_term || []);
      for (const target of new Set(card.links || [])) {
        if (target === card.address || !byAddress.has(target)) continue;
        if (terms.has(target)) addToBucket(uses, target, card.address);
        if (isOrdinary(card, target, terms, mixed)) addToBucket(refers, target, card.address);
      }
    }
    const inboundCount = (address) => new Set([...(refers.get(address) || []), ...(uses.get(address) || [])]).size;
    const summaries = data.cards.map((card) => {
      const { text, html, bibtex, hubs, broken, models, model, outbound, style, style_id, styles, ...summary } = card;
      // A Card can keep its own Workspace when it appears in another tree.
      return {
        ...summary, ...cardAppearance(appearance, data.tree, card, homeStations.get(card.address)),
        tree: data.tree.id, workspace: card.workspace ?? data.tree.workspace, inbound: inboundCount(card.address), lock: null, pinned_by: [],
      };
    });
    const summaryByAddress = new Map(summaries.map((summary) => [summary.address, summary]));
    const search = data.cards.map((card) => {
      const text = visibleText(card.text);
      return { card, text, foldedTitle: (card.title || '').toLowerCase(), foldedText: text.toLowerCase() };
    });
    const ix = { data, appearance, warnings, byAddress, homeStations, outside, direct, sides, refers, uses, summaries, summaryByAddress, search, spreads: { current: null, spreads: [] } };
    connectionTree(ix);
    return ix;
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
      ...cardAppearance(ix.appearance, ix.data.tree, card, ix.homeStations.get(address)),
      styles: Object.fromEntries(ix.appearance.styles),
      archive_revision: ix.data.exported?.archive_revision ?? 0,
      address,
      card_id: card.card_id,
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
    return ix.occurrencesByCardId
      ? coordinateOccurrences(ix, card.card_id, address).filter((place) => place.status === 'live')
      : [{ coord_id: address, coord: address, tree: ix.data.tree.id, tree_role: ix.data.tree.kind,
          ...(ix.data.version >= 4 || ix.data.appearance != null ? cardAppearance(ix.appearance, ix.data.tree, card) : {}),
          is_filing: true, can_edit_coordinate: false, status: 'live' }];
  }

  /** `/api/places?ats=…`: the coordinates of each packaged Card; a Card outside the package has none. */
  function placesAnswer(ix, query) {
    const places = {};
    for (const at of (query.get('ats') || '').split(',').filter(Boolean)) {
      const card = ix.byAddress.get(at);
      places[at] = card ? placesOf(ix, card, at) : [];
    }
    return { archive_revision: ix.data.exported?.archive_revision ?? 0, styles: Object.fromEntries(ix.appearance.styles), places };
  }

  function treeRow(ix) {
    const { tree, cards } = ix.data;
    const count = (type) => cards.filter((card) => card.type === type).length;
    return {
      ...tree,
      ...treeAppearance(ix.appearance, tree.id, tree.tree_id, tree.kind),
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
  function previousInRun(addresses, prefix, slot) {
    const previous = prefix + (slot - 1n);
    if (addresses.has(previous)) return previous;
    let best = 0n;
    let address = null;
    for (const candidate of addresses.keys()) {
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
    const connection = connectionAddress(address);
    if (connection && (connection.card !== undefined || connection.path === '0')) {
      return ix.byAddress.has(connection.handle) ? connection.handle : null;
    }
    const regular = /^([^/~]+)\/([1-9]\d*(?:\|(?:[1-9]\d*|[a-z]+))*)$/.exec(address);
    const tree = connection?.handle ?? regular?.[1];
    const path = connection?.path ?? regular?.[2];
    if (!path) return null;
    const addresses = connection ? (ix.byCoordPath ?? ix.byAddress) : ix.byAddress;
    const root = (connection || /^\d+$/.test(tree)) ? tree + '/0' : tree;
    const segments = path.split('|');
    while (segments.length) {
      const last = segments.pop();
      const prefix = tree + '/' + (segments.length ? segments.join('|') + '|' : '');
      const slot = /^\d+$/.test(last) ? BigInt(last) : 0n;
      if (slot > 1n) {
        const previous = previousInRun(addresses, prefix, slot);
        if (previous) return previous;
      }
      const parent = segments.length ? prefix.slice(0, -1) : root;
      if (addresses.has(parent)) return parent;
    }
    return connection && ix.byAddress.has(tree) ? tree : null;
  }

  function resolve(ix, query) {
    const ats = query.get('ats');
    if (ats != null) {
      const targets = ats.split(',').filter(Boolean);
      if (targets.length > 400) return { status: 400, body: { error: '`ats` accepts up to 400 targets' } };
      const resolved = Object.fromEntries(targets.map((at) => [at, ix.summaryByAddress.get(at) ?? null]));
      const styles = new Map();
      for (const card of Object.values(resolved)) {
        if (!card) continue;
        for (const id of [...card.style_ids, card.tree_style_id]) {
          const style = ix.appearance.styles.get(id);
          if (style) styles.set(id, style);
        }
      }
      return { status: 200, body: { resolved, styles: Object.fromEntries(styles) } };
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
      styles: Object.fromEntries(ix.appearance.styles),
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
      ...cardAppearance(ix.appearance, tree, card, ix.homeStations.get(card.address)),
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
    const stations = packageStations(ix.data);
    if (!stations) return null;
    if (ix.connection) return ix.connection;
    const meta = ix.data.tree;
    const handle = ct?.handle ?? meta.id;
    const treeId = meta.tree_id ?? handle;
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
      const missing = missingStation(s);
      const slot = s.slot ?? ordinal;
      const home = missing ? null : ix.byAddress.get(s.address);
      const workspace = s.home_workspace === undefined ? (home?.workspace ?? meta.workspace) : s.home_workspace;
      return {
        ...(missing
          ? { style_ids: [], tree_style_id: null, home_role: role(s.address), can_style_card: false, can_style_tree: false }
          : cardAppearance(ix.appearance, meta, home, s)),
        station: id, coord_id: id, placement_id: id, coord: s.coord,
        card_id: s.card_id ?? (missing ? `missing:${id}` : home?.card_id ?? s.address),
        edge: s.edge, parent, parent_coord_id: parent, parent_id: parent, slot, ordinal: slot,
        is_filing: s.is_filing ?? (s.edge === 'root' || s.origin === 'native'),
        gloss: s.gloss ?? null, host: handle, tree: handle, tree_id: treeId, tree_role: meta.kind, host_workspace: meta.workspace,
        address: s.address, title: s.title, state: s.state, status: missing ? 'missing' : 'live',
        home_address: s.address,
        type: home?.type ?? s.type,
        facet: home?.facet ?? s.facet ?? null, emphasis: home?.emphasis ?? s.emphasis ?? null,
        level: home?.level ?? s.level ?? null, form: home?.form ?? s.form ?? null,
        home_workspace: workspace, origin: s.origin || 'mount',
        can_edit_card: false, can_edit_coordinate: false, can_edit_placement: false, citation: `[[${s.address}]]`,
        bookmark: `place:${id}`, offline_state: missing ? (s.detail || 'Missing mount (deleted in archive)') : 'in-package',
      };
    });
    const byId = new Map();
    ix.byCoordId = byId;
    ix.byCoordPath = new Map();
    ix.occurrencesByCardId = new Map();
    ix.liveOccurrencesByAddress = new Map();
    ix.coordinateOrder = new WeakMap();
    for (const [order, place] of coordinates.entries()) {
      byId.set(place.coord_id, place);
      ix.byCoordPath.set(place.coord, place);
      addToBucket(ix.occurrencesByCardId, place.card_id, place);
      if (place.status === 'live') addToBucket(ix.liveOccurrencesByAddress, place.home_address, place);
      ix.coordinateOrder.set(place, order);
    }
    for (const occurrences of ix.occurrencesByCardId.values()) {
      for (const place of occurrences) {
        place.places = occurrences.length;
        place.repeat_count = place.places;
      }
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
      ...treeAppearance(ix.appearance, handle, meta.tree_id, meta.kind, null, ct?.hue ?? meta.hue),
      // An untitled root (its title is its own handle) reads as untitled offline too (D2).
      tree: handle, tree_id: treeId, tree_role: meta.kind, title: untitled ? '' : meta.title, untitled,
      workspace: meta.workspace, purpose: ct?.purpose ?? null,
      styles: Object.fromEntries(ix.appearance.styles),
      root_coord_id: rootId, root_placement_id: rootId, coordinates, placements: coordinates,
      total_coordinates: coordinates.length, total_placements: coordinates.length,
      archive_revision: ix.data.exported?.archive_revision ?? 0,
      connections, mounted, native, missing: coordinates.filter((p) => p.status === 'missing').length,
      locked: false, can_edit_tree: false, counts: `${mounted} mounted · ${native} native · ${connections.length} connections`,
    };
    ix.connection = tree;
    return tree;
  }

  /** Older exports can identify a live occurrence by its home address instead of its Card ID. */
  function coordinateOccurrences(ix, cardId, homeAddress) {
    const byCard = ix.occurrencesByCardId?.get(cardId) || [];
    const byAddress = homeAddress == null ? [] : ix.liveOccurrencesByAddress?.get(homeAddress) || [];
    if (!byCard.length) return byAddress;
    const additional = byAddress.filter((place) => place.card_id !== cardId);
    if (!additional.length) return byCard;
    return [...byCard, ...additional].sort((a, b) => ix.coordinateOrder.get(a) - ix.coordinateOrder.get(b));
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
    if (args.tree != null && ['get_connection_tree', 'get_tree_coordinates', 'list_connections'].includes(tool)) {
      const meta = ix.data.tree;
      const aliases = [meta.id, meta.root, meta.tree_id, ix.data.connection_tree?.handle];
      const name = typeof args.tree === 'string' ? args.tree : '';
      const requested = treeKey(name);
      const handle = ix.data.connection_tree?.handle ?? meta.id;
      const shorthand = isConnection && /^[1-9]\d*$/.test(name) && handle === `~${name}` && connectionAddress(handle);
      if (!shorthand && (!requested || !aliases.some((alias) => alias != null && treeKey(alias) === requested))) {
        return { status: 404, body: { error: `Tree \`${name}\` is outside this portable export.` } };
      }
    }
    const tree = connectionTree(ix);
    if (tool === 'list_coordinates' || tool === 'list_placements') {
      const at = String(args.card_id ?? (args.target_coord_id ? `place:${args.target_coord_id}` : args.at) ?? '');
      const bookmark = at.startsWith('place:');
      const resolvedCardId = bookmark
        ? ix.byCoordId?.get(at.slice(6))?.card_id
        : ix.byCoordPath?.get(at)?.card_id ?? ix.byAddress.get(at)?.card_id ?? at;
      const coordinates = coordinateOccurrences(ix, resolvedCardId, bookmark ? null : at).slice();
      const [first] = coordinates;
      const home = first ? (first.status === 'live' ? first.home_address : null) : (ix.byAddress.has(at) ? at : null);
      const styles = Object.fromEntries(ix.appearance.styles);
      if (tool === 'list_placements' && !first) return ok({ placements: [], home, styles });
      return ok({
        card_id: first?.card_id, home, placements: coordinates, coordinates, places: coordinates.length,
        filing_coord_id: coordinates.find((p) => p.is_filing)?.coord_id ?? null,
        styles,
        archive_revision: tree?.archive_revision ?? ix.data.exported?.archive_revision ?? 0,
      });
    }
    if (!tree || (tool === 'get_connection_tree' && !isConnection)) {
      return { status: 400, body: { error: tool === 'get_tree_coordinates' ? 'This export holds no Coordinate data.' : 'This export holds no Connection tree.' } };
    }
    switch (tool) {
      case 'list_connection_trees': {
        const { coordinates, placements, connections, styles, ...summary } = tree;
        return ok({ trees: [{ ...summary, connections: connections.length }], styles, archive_revision: tree.archive_revision });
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
          const answer = {
            ...treeAppearance(ix.appearance, tree.id, tree.tree_id, tree.kind),
            tree: tree.id, tree_id: tree.tree_id, root: tree.root, workspace: tree.workspace, kind: tree.kind, title: tree.title, cards: ix.summaries,
            styles: Object.fromEntries(ix.appearance.styles),
            archive_revision: ix.data.exported?.archive_revision ?? 0,
          };
          if (ix.data.version === 4) {
            const view = connectionTree(ix);
            if (view) Object.assign(answer, {
              tree_id: view.tree_id, root_coord_id: view.root_coord_id, role: view.tree_role,
              coordinates: view.coordinates, connections: view.connections, archive_revision: view.archive_revision,
            });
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
    if (method === 'POST' && (route === 'styles' || route.startsWith('styles/') || ['card/style', 'card/styles/add',
      'card/styles/remove', 'card/surface', 'tree/style'].includes(route))) {
      return { status: 409, body: { error: 'Card and tree styles are read-only in portable exports.', portable: true } };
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
    const hint = sep >= 0 ? title.slice(sep + 3) : (title ?? '').trim();
    const connection = connectionAddress(hint);
    const useHint = connection ? connection.path === undefined : sep >= 0 && hint !== '' && !hint.includes('~');
    return { target: useHint ? hint : target, meaning: sep >= 0 ? title.slice(0, sep) : '' };
  }

  /** The `data:` address of a stored figure, or `null` for anything that is not plainly an image. */
  function figureSource(artifact) {
    if (!artifact || !/^image\/(png|jpeg|gif|webp|bmp|svg\+xml)$/.test(artifact.type)) return null;
    const b64 = artifact.base64 || '';
    if (typeof b64 !== 'string' || !b64 || b64.length % 4 !== 0 || !/^[A-Za-z0-9+/]+={0,2}$/.test(b64)) return null;
    return `data:${artifact.type};base64,${b64}`;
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
