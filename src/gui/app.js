/* zt gui — a slip-box desk for ZT Cards. */
(() => {
  'use strict';

  // The service's token; a restarted service brings a new one (see heartbeat).
  let TOKEN = document.querySelector('meta[name="zt-token"]').content;

  // ---------------------------------------------------------------- helpers
  const $ = (selector, root = document) => root.querySelector(selector);

  function h(tag, props, ...kids) {
    const node = document.createElement(tag);
    for (const [key, value] of Object.entries(props || {})) {
      if (value == null || value === false) continue;
      if (key === 'class') node.className = value;
      else if (key === 'text') node.textContent = value;
      else if (key === 'html') node.innerHTML = value;
      else if (key.startsWith('on')) node.addEventListener(key.slice(2), value);
      else if (key === 'dataset') for (const [name, item] of Object.entries(value)) { if (item != null) node.dataset[name] = item; }
      else node.setAttribute(key, value === true ? '' : value);
    }
    for (const kid of kids.flat(Infinity)) {
      if (kid == null || kid === false) continue;
      node.append(kid instanceof Node ? kid : String(kid));
    }
    return node;
  }

  function svg(tag, attrs) {
    const node = document.createElementNS('http://www.w3.org/2000/svg', tag);
    for (const [key, value] of Object.entries(attrs || {})) node.setAttribute(key, value);
    return node;
  }

  const SVG_NS = 'http://www.w3.org/2000/svg';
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
    path: ['d'], circle: ['cx', 'cy', 'r'], rect: ['x', 'y', 'width', 'height', 'rx', 'ry'],
    line: ['x1', 'y1', 'x2', 'y2'], polyline: ['points'], polygon: ['points'],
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

  const sealTemplates = new Map();

  /** Parse off-document and copy only the geometry and paint we can render safely. */
  function buildSafeSvg(svgText, id) {
    const cached = id && sealTemplates.get(id);
    if (cached && cached.svg === svgText) return cached.node.cloneNode(true);
    if (cached) sealTemplates.delete(id);
    const encoder = new TextEncoder();
    if (typeof svgText !== 'string' || encoder.encode(svgText).length > 16 * 1024 || /<!|<\?|&/.test(svgText)) return null;
    const doc = new DOMParser().parseFromString(trimSvg(svgText), 'image/svg+xml');
    const root = doc.documentElement;
    if (root?.tagName !== 'svg' || (root.namespaceURI !== SVG_NS && root.namespaceURI !== null)) return null;
    const box = svgNumbers(root.getAttribute('viewBox') || '');
    if (box.length !== 4 || !box.every(svgNumber) || Number(box[2]) <= 0 || Number(box[3]) <= 0) return null;
    const blank = (node) => node.nodeType === Node.TEXT_NODE && !trimSvg(node.textContent);
    if (root.children.length < 1 || root.children.length > 16) return null;
    const viewBox = box.map(svgNumberText).join(' ');
    const icon = svg('svg', { viewBox, fill: 'currentColor', 'aria-hidden': 'true' });
    const rootPaint = root.hasAttribute('fill') || root.hasAttribute('stroke');
    const copy = (from, to) => {
      const attrs = new Map();
      for (const attr of from.attributes) {
        const { name, namespaceURI } = attr;
        const value = trimSvg(attr.value);
        if (from === root) {
          if (name === 'viewBox' || (name === 'xmlns' && attr.value === SVG_NS)) continue;
          if (['width', 'height'].includes(name) && svgNumber(value.replace(/px$/, ''))
            && Number(value.replace(/px$/, '')) >= 0) continue;
        }
        const safe = namespaceURI ? null : canonicalSvgAttr(from.tagName, name, value);
        if (safe === null) return null;
        attrs.set(name, safe);
      }
      if (from !== root && !rootPaint && !attrs.has('stroke') && !attrs.has('fill')) {
        attrs.set('fill', 'currentColor');
      }
      let markup = '';
      for (const name of [...attrs.keys()].sort()) {
        const value = attrs.get(name);
        to.setAttribute(name, value);
        markup += ` ${name}="${value}"`;
      }
      return markup;
    };
    const rootAttrs = copy(root, icon);
    if (rootAttrs === null) return null;
    // Size the same geometry the service stores, before the live element's presentation attributes.
    let canonical = `<svg viewBox="${viewBox}"${rootAttrs}>`;
    for (const child of root.childNodes) {
      if (blank(child)) continue;
      const tag = child.tagName;
      if (!Object.hasOwn(SVG_GEOMETRY, tag) || child.namespaceURI !== root.namespaceURI
        || ![...child.childNodes].every(blank)) return null;
      if ((tag === 'path' && !child.hasAttribute('d'))
        || (['polyline', 'polygon'].includes(tag) && !child.hasAttribute('points'))) return null;
      const shape = svg(tag);
      const attrs = copy(child, shape);
      if (attrs === null) return null;
      canonical += `<${tag}${attrs}/>`;
      icon.append(shape);
    }
    canonical += '</svg>';
    if (encoder.encode(canonical).length > 4096) return null;
    if (!id) return icon;
    sealTemplates.set(id, { svg: svgText, node: icon });
    return icon.cloneNode(true);
  }

  // A portable export runs this same page with no service behind it (#257): `portable.js` answers
  // `/api/*` from the export, and a function that needs the service says so when it is reached.
  const PORTABLE = window.ZtPortable || window.ZT_PORTABLE || null;
  function notInPortable(what) {
    if (!PORTABLE) return false;
    toast(PORTABLE.notice(what), 'warn');
    return true;
  }

  const readPosts = new Set(['ask', 'export', 'hub/check', 'hub/draft', 'literature/check', 'render', 'scholar/preview']);
  const connectionReads = new Set(['get_connection_tree', 'get_dependencies', 'get_tree_coordinates',
    'list_connection_trees', 'list_connections', 'list_coordinates', 'list_placements', 'list_side_mounts']);
  const APPEARANCE_WRITE_PATHS = new Set([
    'card/styles/add', 'card/styles/remove', 'card/surface', 'tree/style',
    'styles/create', 'styles/update', 'styles/delete',
  ]);

  async function api(path, body, signal, current) {
    const options = { headers: { 'X-ZT-Token': TOKEN }, signal };
    const writing = body !== undefined && !readPosts.has(path)
      && !(path === 'connection' && connectionReads.has(body.tool));
    const changesContent = writing && path !== 'spreads' && !APPEARANCE_WRITE_PATHS.has(path);
    // A change to the Cards may move or delete Cards on a Spread; the server rewrites the
    // Spreads it holds, so it must hold the latest ones first.
    if (changesContent) await spreads.flush();
    // The reader can leave a station while its write waits for the Table's save.
    if (current && !current()) return null;
    if (body !== undefined) {
      options.method = 'POST';
      options.headers['Content-Type'] = 'application/json';
      options.body = JSON.stringify(body);
    }
    let response;
    try {
      response = await fetch('/api/' + path, options);
    } catch (error) {
      // An aborted request (a later move superseded it, #254) is no service failure.
      if (signal?.aborted || error?.name === 'AbortError') throw error;
      throw new Error('the zt service is not responding');
    }
    let data = {};
    if (response.status !== 204) {
      try {
        data = await response.json();
      } catch (error) {
        if (error?.name === 'AbortError' || response.ok) throw error;
      }
    }
    if (!response.ok) {
      data ??= {};
      // A Tree Lock refusal (409) keeps its structured facts: the message leads with its code, and
      // the error carries the refusal, so a dialog can name the Locked tree and keep its draft.
      const error = new Error(ZtLock.refusalText(data.refusal, data.error) || data.message || data.error || response.statusText);
      error.status = response.status;
      error.code = data.code;
      if (response.status === 409 && data.code === 'spread_conflict') {
        error.current = data.current;
      }
      if (response.status === 409 && data.code === 'surface_style_conflict') {
        error.count = data.count;
        error.examples = data.examples;
      }
      if (data.refusal) error.refusal = data.refusal;
      // A Card-check refusal (S04, #146) keeps its typed contract, so the desk can show its lines.
      if (data.check) error.check = data.check;
      throw error;
    }
    if (changesContent && data && data.applied !== false && data.saved !== false && !data.confirm) invalidateArchiveReads();
    return data;
  }

  const enc = encodeURIComponent;
  function lruGet(cache, key) {
    const value = cache.get(key);
    if (value !== undefined) {
      cache.delete(key);
      cache.set(key, value);
    }
    return value;
  }
  function lruSet(cache, key, value, limit) {
    cache.delete(key);
    cache.set(key, value);
    if (cache.size > limit) cache.delete(cache.keys().next().value);
    return value;
  }
  const debounce = (fn, ms) => {
    let timer;
    return (...args) => { clearTimeout(timer); timer = setTimeout(() => fn(...args), ms); };
  };
  function onNextFrame(draw) {
    let frame = null;
    return () => {
      if (frame !== null) cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => { frame = null; draw(); });
    };
  }
  const store = {
    get(key) { try { return localStorage.getItem(key); } catch { return null; } },
    set(key, value) { try { localStorage.setItem(key, value); } catch { /* private mode */ } },
  };
  const isTyping = (target) =>
    target && (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA' || target.isContentEditable);

  /**
   * A short note in the corner; `action` adds one button to it (`{label, run}`), `extra` one more
   * node under the line (the save note's check slip). A note with `extra` stays while the pointer
   * rests on it, so its folded lines can be read.
   */
  function toast(message, kind, action, extra) {
    const node = h('div', { class: 'toast' + (kind === 'err' ? ' err' : kind === 'warn' ? ' warn' : ''), text: message });
    if (action) {
      node.append(h('button', {
        class: 'toast-act', type: 'button', text: action.label,
        onclick: () => { node.remove(); action.run(); },
      }));
    }
    if (extra) node.append(extra);
    $('#toasts').append(node);
    const life = action ? 9000 : kind === 'err' || kind === 'warn' ? (extra ? 9000 : 6000) : extra ? 5000 : 3200;
    let timer = setTimeout(() => node.remove(), life);
    if (extra) {
      node.addEventListener('mouseenter', () => clearTimeout(timer));
      node.addEventListener('mouseleave', () => { clearTimeout(timer); timer = setTimeout(() => node.remove(), 2500); });
    }
    return node;
  }

  // ------------------------------------------------------------ address stamp
  // A Card's address is its name in the box, and the stamp in the card's corner is where the eye
  // looks for it. The stamp carries a perforated stub on its left with two overlapping slips: a
  // press on the stub takes a copy of the address. The copy shows where it was taken: the stamp
  // sinks and inks, an impression of the address lifts off it into the hand, and the slips turn
  // into a tick. In the reader the whole stamp copies; where the stamp opens its Card (a card on
  // the study desk or pulled out of the box) only the stub copies. `c`, and Ctrl+C with nothing
  // selected, copy the open Card's address from any view.

  /** The stub's mark: a slip with its copy behind it, and the tick it turns into once copied. */
  function copyGlyph() {
    const icon = svg('svg', { class: 'copy-glyph', viewBox: '0 0 12 12', 'aria-hidden': 'true', focusable: 'false' });
    icon.append(
      svg('path', { class: 'slip', d: 'M1.6 8.1V2.6a1 1 0 0 1 1-1h5.1' }),
      svg('rect', { class: 'slip', x: '4', y: '3.7', width: '6.6', height: '7', rx: '1' }),
      svg('path', { class: 'tick', d: 'M2.6 6.5 5 8.8 9.6 3.4', pathLength: '1' }));
    return icon;
  }

  /** Put text on the clipboard: the Clipboard API, else a hidden field and the copy command. */
  async function copyText(text) {
    try {
      await navigator.clipboard.writeText(text);
      return true;
    } catch { /* no permission or no focus: the copy command below still works on a press */ }
    const keep = document.activeElement;
    const field = h('textarea', { class: 'copy-buffer', readonly: true, 'aria-hidden': 'true', tabindex: '-1' });
    field.value = text;
    document.body.append(field);
    field.select();
    let copied = false;
    try { copied = document.execCommand('copy'); } catch { copied = false; }
    field.remove();
    if (keep && typeof keep.focus === 'function') keep.focus({ preventScroll: true });
    return copied;
  }

  /** The stamp that shows this address in view, if one does: the reader's before any other. */
  function visibleStamp(address) {
    const stamps = [...document.querySelectorAll('.stamp[data-address]')].filter((node) => node.dataset.address === address);
    stamps.sort((a, b) => Number(!a.closest('#reader')) - Number(!b.closest('#reader')));
    return stamps.find((node) => {
      const box = node.getBoundingClientRect();
      return box.width > 0 && box.bottom > 0 && box.top < innerHeight && box.right > 0 && box.left < innerWidth;
    }) || null;
  }

  /** The copy, shown on the stamp it came from; with no stamp in view, a note in the corner. */
  function stampCopied(stamp, address) {
    if (!stamp) { toast(`Copied the address ${address}`); return; }
    stamp.classList.remove('copied');
    void stamp.offsetWidth; // restart the press when the same stamp is pressed again
    stamp.classList.add('copied');
    stamp.querySelector('.addr-impression')?.remove();
    const impression = h('span', { class: 'addr-impression', 'aria-hidden': 'true', text: address });
    impression.addEventListener('animationend', () => impression.remove());
    stamp.append(impression);
    const said = stamp.querySelector('.addr-said');
    if (said) said.textContent = `Copied the address ${address}`;
    clearTimeout(stamp.copiedTimer);
    stamp.copiedTimer = setTimeout(() => {
      stamp.classList.remove('copied');
      if (said) said.textContent = '';
    }, 1500);
  }

  /** Copy a Card's address; a refused clipboard leaves the address selected in a note instead. */
  async function copyAddress(address, stamp) {
    if (await copyText(address)) { stampCopied(stamp && stamp.isConnected ? stamp : visibleStamp(address), address); return; }
    const words = h('span', { class: 'toast-address', text: address });
    toast('The browser refused the clipboard. The address is selected: press Ctrl+C.', 'warn', null, words);
    const range = document.createRange();
    range.selectNodeContents(words);
    getSelection().removeAllRanges();
    getSelection().addRange(range);
  }

  /**
   * The address stamp of a Card: one stamp for every coordinate a Card has, in every view. Pressing
   * it copies the coordinate it prints (the perforated stub shows it copies); it never navigates,
   * so a stamp means the same thing everywhere.
   */
  function addressStamp(address) {
    const stamp = h('span', { class: 'stamp', dataset: { address } });
    const copy = (event) => { event.stopPropagation(); copyAddress(address, stamp).catch(fail); };
    const label = `Copy the address ${address}`;
    stamp.append(h('button', { class: 'addr-whole', type: 'button', title: 'Copy the address (c)', 'aria-label': label, onclick: copy },
      h('span', { class: 'addr-stub' }, copyGlyph()),
      h('span', { class: 'addr-text', text: address })));
    stamp.append(h('span', { class: 'addr-said', role: 'status' }));
    return stamp;
  }

  /**
   * The check slip under a save note (S04, #146): the stage and the advice count on one faint line,
   * then the advice this save added before the advice the Card already carried, at most three and
   * the rest folded under `+N`. The versions that decided sit in the slip's tooltip.
   */
  function checkSlip(note) {
    const row = (line) => h('li', { class: 'toast-check-line' + (line.legacy ? ' legacy' : '') },
      h('b', { text: line.rule }), ' ', line.text, line.legacy ? h('i', { text: ' · already there' }) : null);
    return h('div', { class: 'toast-check', title: note.versions },
      h('div', { class: 'toast-check-head', text: note.summary }),
      note.shown.length ? h('ul', {}, note.shown.map(row)) : null,
      note.folded.length ? h('details', {}, h('summary', { text: `+${note.folded.length} more` }), h('ul', {}, note.folded.map(row))) : null);
  }

  /** The last accepted write's answer, kept by its save until `afterChange` shows its check. */
  let accepted = null;
  const keep = (result) => { accepted = result; return result.address; };
  const notifiedSpreadConflicts = new WeakSet();
  /**
   * Show an error. A write the Lock state refuses (the page's own gate, S05 #128, or a server
   * refusal) names its tree, so the note carries the way to that tree's lock panel.
   */
  const fail = (error) => {
    if (error?.code === 'spread_conflict') {
      if (notifiedSpreadConflicts.has(error)) return;
      notifiedSpreadConflicts.add(error);
      toast('The saved Spreads changed elsewhere. Your edits are still on the Table.', 'err',
        { label: 'Discard local Spread edits', run: () => spreads.useSaved(error) });
      return;
    }
    const tree = error && (error.gate ? error.gate.tree : error.refusal ? ZtLock.refusalTree(error.refusal) : null);
    toast((error && error.message) || String(error), 'err',
      tree ? { label: 'Lock panel', run: () => lockPanel(tree).catch(fail) } : null);
  };

  function warnBackgroundRead(message, error) {
    if (error?.name !== 'AbortError') console.warn(message, error);
  }

  /**
   * Refuse a write the open Card's Lock state does not allow (S05, #128), before any dialog
   * opens: throws the explanation, which names the Locked tree (or the pinning trees and their
   * source Cards). Every entry point — button, key, command bar, menu — reaches its write through
   * a function that calls this, so they all honour the same state. The server still decides.
   */
  function gateWrite(card, action) {
    const gate = ZtLock.writeGate(card, action, effectiveLocks());
    if (gate.allowed) return;
    const error = new Error(gate.why);
    error.gate = gate;
    throw error;
  }

  /** Mirrors `parent_location` in the backend. */
  function parentOf(address) {
    const slash = address.indexOf('/');
    if (slash < 0) return null;
    const tree = address.slice(0, slash);
    const segments = address.slice(slash + 1).split('|');
    if (segments.length === 1 && segments[0] === '0') return null;
    const last = segments[segments.length - 1];
    if (/^[a-z]+$/.test(last)) return tree + '/' + segments.slice(0, -1).join('|');
    const number = parseInt(last, 10);
    if (number > 1) {
      segments[segments.length - 1] = String(number - 1);
      return tree + '/' + segments.join('|');
    }
    if (segments.length > 1) return tree + '/' + segments.slice(0, -1).join('|');
    return /^\d+$/.test(tree) ? tree + '/0' : tree;
  }
  const cssVar = (name) => getComputedStyle(document.documentElement).getPropertyValue(name).trim();

  // ------------------------------------------------------------------ state
  const appearance = {
    revision: null,
    appearanceWrites: null,
    definitions: new Map(),
    cardBindings: new Map(),
    treeBindings: new Map(),
    deleted: new Set(),
    // The full bindings response is sparse. An omitted identity in that snapshot has no binding.
    bindingsComplete: false,
    bindingResetGen: null,
    definitionBaseline: null,
    // Only a full library can rule out a style whose create reply is still in flight.
    libraryRevision: null,
    definitionRevisions: new Map(),
    needsSync: false,
    effectiveStyleIds,
    effectiveTreeStyleId,
    styleById,
  };

  const state = {
    overview: null,
    appearance,
    contentRevision: null,
    appearanceWrites: null,
    spreadWrites: null,
    spreadsNeedsSync: true,
    resetGen: null,
    treeMeta: new Map(),
    // The reader features the service has on (S28, #121): `/api/overview.features`, taken at boot
    // and on every overview read, so a switch shows on the next 4 s poll without a reload.
    features: ZtFeatures.read(null),
    byAddress: { get: lookupNode, has: (address) => Boolean(lookupNode(address)) },
    resolvedCache: new Map(),
    visitedMeta: new Map(),
    overviewTreesById: new Map(),
    overviewRoots: new Map(),
    prepared: null,
    byCoordId: new Map(), // Coordinate ID -> occurrence in the active tree
    coordinatesByCard: new Map(), // Canonical address -> active-tree occurrences
    activeCoordId: null, // Explicit Topic or Literature bookmark
    unmappedStation: null,
    prints: null,         // tree -> fingerprint reported by the overview
    fingerprint: '',
    routeHash: null,
    navigation: null,
    pointer: null,        // Card address, or null for ROOT
    card: null,
    tree: null,
    outline: null,        // the current tree as an outline (layout.js)
    expandAll: store.get('zt-expand') === '1',
    // Term edges (S16, #158): a Term use is a vocabulary reference, not a reasoning Link, so the
    // Map, the Table and the Constellation leave its edge out until the reader shows them.
    termEdges: store.get('zt-term-edges') === '1',
    crossEdges: store.get('zt-cross-edges') === '1',
    crossSourceTreeId: null,
    connListing: null,
    connectionTreesById: new Map(),
    subtreesByParentId: new Map(),
    subtreeCountsByParentId: new Map(),
    mode: ['constellation', 'table'].includes(store.get('zt-mode')) ? store.get('zt-mode') : 'map',
    // The Workspace shown at ROOT and given new trees; it follows the Pointer.
    workspace: store.get('zt-workspace') === 'agent' ? 'agent' : 'human',
    editing: false,
    landing: false,       // a card carried from the search tray is landing in the reader
    // The on-demand Locks summary. The overview supplies the active seals for ordinary reading.
    locks: null,
    activeLocks: [],
    lockIntegrity: null,
  };

  const MAX_PREPARED_TREES = 6;
  const preparedTrees = new Map();
  let archiveReadGeneration = 0;

  function invalidateArchiveReads() {
    archiveReadGeneration++;
    preparedTrees.clear();
    clearCardCache();
    clearTimeout(placesCache.timer);
    Object.assign(placesCache, { revision: null, rows: new Map(), asked: new Set(), queue: new Set(),
      timer: null, waiting: new Set() });
    resolveGeneration++;
    state.resolvedCache.clear();
    missingNodes.clear();
    resolvingNodes.clear();
    clearSpan();
  }

  const WORKSPACES = {
    human: { label: 'Human', short: 'human', mcp: 'read-only for AI agents' },
    agent: { label: 'AI agent', short: 'agent', mcp: 'written by AI agents over MCP' },
  };
  const wsLabel = (id) => (WORKSPACES[id] || WORKSPACES.human).label;
  const nodeWorkspace = (address) => state.byAddress.get(address)?.workspace;

  const addressTree = (address) => address ? CONN.treeOf(address) : undefined;
  const rootSummary = (tree) => ({
    ...tree, tree_style_id: tree.tree_style_id ?? null,
    style_ids: [], address: tree.root, edge: 'root', links: [],
  });

  const styleId = (style) => style?.style_id ?? style?.id ?? null;
  const hexColor = (value) => typeof value === 'string' && /^#[\da-f]{6}$/i.test(value) ? value.toLowerCase() : null;
  const treeKey = (key) => typeof key === 'string' ? key.replace(/^conn:/, '') : key;

  const appearanceFloor = () => Math.max(
    appearance.revision ?? -1,
    appearance.definitionBaseline ?? -1,
    state.revision ?? -1,
  );
  const observedAppearanceWrites = () => Math.max(
    appearance.appearanceWrites ?? -1,
    state.appearanceWrites ?? -1,
    state.overview?.appearance_writes ?? -1,
  );
  const staleAppearance = (revision) => revision != null && revision < appearanceFloor();

  function rememberStyle(style, revision, id = styleId(style)) {
    if (!style || !id || appearance.deleted.has(id)) return;
    if (appearance.definitions.has(id) && (revision == null || revision < appearance.definitionRevisions.get(id))) return;
    if (appearance.definitionBaseline != null && (revision == null || revision < appearance.definitionBaseline)) return;
    const template = sealTemplates.get(id);
    if (template && template.svg !== style.svg) sealTemplates.delete(id);
    appearance.definitions.set(id, style);
    if (revision != null) appearance.definitionRevisions.set(id, revision);
  }

  function registerStyles(styles, revision) {
    if (Array.isArray(styles)) {
      for (const style of styles) rememberStyle(style, revision);
    } else {
      for (const [id, style] of Object.entries(styles || {})) rememberStyle(style, revision, id);
    }
  }

  function replaceStyles(styles, revision, { bindings = false } = {}) {
    const floor = bindings ? appearance.definitionBaseline : appearanceFloor();
    if (revision != null && floor != null && revision < floor) return false;
    for (const [id] of appearance.definitions) {
      if (styles.has(id)) continue;
      if (appearance.definitionRevisions.get(id) > revision) return false;
    }
    for (const id of appearance.definitions.keys()) {
      if (styles.has(id)) continue;
      appearance.deleted.add(id);
      appearance.definitions.delete(id);
      appearance.definitionRevisions.delete(id);
      sealTemplates.delete(id);
    }
    for (const [id, style] of styles) rememberStyle(style, revision, id);
    if (revision != null) {
      appearance.definitionBaseline = Math.max(appearance.definitionBaseline ?? -1, revision);
      appearance.libraryRevision = revision;
    }
    return true;
  }

  function rememberTreeAppearance(tree) {
    const revision = tree.archive_revision;
    registerStyles(tree.styles, revision);
    const key = treeKey(tree.tree ?? tree.home_tree_key);
    const id = tree.tree_id ?? tree.home_tree_id;
    if (!key && !id) return;
    const old = state.treeMeta.get(id ?? key);
    if (revision != null && revision < old?.archive_revision) return;
    const meta = {
      tree_id: id ?? old?.tree_id,
      style_id: tree.tree_style_id === undefined ? old?.style_id : tree.tree_style_id,
      archive_revision: revision ?? old?.archive_revision,
      hue: tree.hue ?? tree.home_hue ?? old?.hue,
      kind: tree.tree_role ?? tree.role ?? tree.home_role ?? tree.kind ?? old?.kind,
      workspace: tree.workspace ?? old?.workspace,
      can_style_tree: tree.can_style_tree ?? old?.can_style_tree,
    };
    if (key && !(revision < state.treeMeta.get(key)?.archive_revision)) state.treeMeta.set(key, meta);
    if (meta.tree_id) state.treeMeta.set(meta.tree_id, meta);
  }

  function rememberCardAppearance(card, revision = card?.archive_revision) {
    if (!card) return;
    registerStyles(card.styles, revision);
    if (card.home_tree_key || card.home_tree_id) {
      rememberTreeAppearance({
        home_tree_key: card.home_tree_key, home_tree_id: card.home_tree_id,
        home_role: card.home_role, home_hue: card.home_hue, can_style_tree: card.can_style_tree,
        workspace: card.home_workspace ?? card.workspace,
        archive_revision: revision,
        tree_style_id: card.tree_style_id,
      });
    }
  }

  function rememberTreeResponse(tree) {
    if (!tree) return;
    const revision = tree.archive_revision;
    rememberTreeAppearance(tree);
    for (const card of tree.cards || []) rememberCardAppearance(card, revision);
    for (const card of Object.values(tree.coordinate_cards || {})) rememberCardAppearance(card, revision);
    for (const row of coordinateRows(tree)) {
      if (row.status !== 'missing') rememberCardAppearance(row, revision);
    }
  }

  function resolveStyle(id, inline, revision) {
    const deleted = state.appearance?.deleted ?? state.deletedStyles;
    if (deleted.has(id)) return null;
    const baseline = state.appearance?.definitionBaseline;
    const inlineAllowed = id === '__preview__' || (!staleAppearance(revision)
      && (baseline == null || (revision != null && revision >= baseline)));
    const style = (state.appearance ? state.appearance.styleById(id) : state.styles.get(id))
      ?? (inlineAllowed ? inline : null) ?? null;
    return style && id && !styleId(style) ? { ...style, style_id: id } : style;
  }

  function styleById(id) {
    return appearance.definitions.get(id) ?? null;
  }

  function cardStyleIds(card) {
    const ids = card?.style_ids ?? card?.styleIds;
    return Array.isArray(ids) ? ids : null;
  }

  function bindingsAreCurrent() {
    return appearance.bindingsComplete && appearance.bindingResetGen === state.resetGen
      && appearance.appearanceWrites === observedAppearanceWrites() && !appearance.needsSync;
  }

  function effectiveStyleIds(card, occurrence) {
    const cardId = occurrence?.card_id || occurrence?.cardId || card?.card_id;
    let ids;
    if (occurrence?.status === 'missing' || card?.status === 'missing'
      || (occurrence?.status === 'live' && !cardId && !PORTABLE)) return [];
    if (cardId && appearance.cardBindings.has(cardId)) ids = appearance.cardBindings.get(cardId);
    else if (cardId && bindingsAreCurrent()) ids = [];
    else ids = cardStyleIds(occurrence) ?? cardStyleIds(card) ?? [];
    return ids.filter((id) => !appearance.deleted.has(id));
  }

  function effectiveTreeStyleId(treeId, fallback) {
    let id = fallback;
    if (treeId && appearance.treeBindings.has(treeId)) id = appearance.treeBindings.get(treeId);
    else if (treeId && bindingsAreCurrent()) id = null;
    return id == null || appearance.deleted.has(id) ? null : id;
  }

  function resolveCardStyles(card, occurrence = card?.coordinate ?? card?.station) {
    const ids = state.appearance?.effectiveStyleIds(card, occurrence) ?? cardStyleIds(occurrence) ?? cardStyleIds(card) ?? [];
    const revision = card?.archive_revision;
    const definitions = new Map();
    for (const row of [card, occurrence]) {
      if (Array.isArray(row?.styles)) {
        for (const style of row.styles) if (style) definitions.set(styleId(style), style);
      } else {
        for (const [id, style] of Object.entries(row?.styles || {})) definitions.set(id, style);
      }
    }
    return [...new Set(ids)].sort()
      .map((id) => resolveStyle(id, definitions.get(id), revision))
      .filter(Boolean);
  }

  function resolveTreeStyle(treeKeyOrId) {
    const tree = typeof treeKeyOrId === 'object' ? treeKeyOrId : null;
    if (tree?.missing) return null;
    const key = treeKey(tree?.tree ?? tree?.home_tree_key ?? treeKeyOrId);
    const treeId = tree?.tree_id ?? tree?.home_tree_id;
    const meta = state.treeMeta.get(treeId ?? key);
    const useMeta = !tree || (meta && tree.archive_revision < meta.archive_revision);
    const fallback = useMeta || tree.tree_style_id === undefined ? meta?.style_id : tree.tree_style_id;
    const id = state.appearance ? state.appearance.effectiveTreeStyleId(treeId ?? meta?.tree_id, fallback) : fallback;
    return resolveStyle(id);
  }

  function treeHueOf(treeKeyOrId, role, explicitHue) {
    const key = treeKey(treeKeyOrId);
    const meta = state.treeMeta.get(key);
    return explicitHue ?? meta?.hue ?? CONN.treeHue(meta?.tree_id ?? key, role ?? meta?.kind);
  }

  const automaticTreeInk = 'oklch(var(--tree-l) var(--tree-c) var(--tree-h))';
  const luminance = (hex) => {
    const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255)
      .map((c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  const contrast = (a, b) => {
    const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
    return (hi + 0.05) / (lo + 0.05);
  };
  /**
   * A Tree style's ink for text on the card stock (stamps, drawer labels, origin stripe): its edge
   * colour, or its fill colour on the paper where the fill reads better. Gold on lapis writes
   * lapis on light stock and gold on dark stock; the seal keeps both colours as designed.
   */
  function explicitTreeInk(style) {
    const edge = hexColor(style?.edge);
    const fill = hexColor(style?.fill);
    if (!edge || !fill) return edge ?? fill;
    const pick = (paper) => (contrast(fill, paper) > contrast(edge, paper) ? fill : edge);
    const light = pick('#fdfaf2');
    const dark = pick('#292722');
    return light === dark ? light : `light-dark(${light}, ${dark})`;
  }
  const styleSignature = (style) => style ? [styleId(style), style.name, style.fill, style.edge, style.svg] : null;

  function cardAppearance(card, { host, station = card.station ?? card.coordinate,
    isRoot = card.edge === 'root' || card.context === 'tree-root', missing = station?.status === 'missing' || card.status === 'missing' } = {}) {
    missing ||= Boolean(state.appearance && !PORTABLE && station?.status === 'live' && !(station.card_id || station.cardId || card.card_id));
    const homeTreeId = station?.homeTreeId ?? station?.home_tree_id ?? card.home_tree_id;
    const homeKey = station?.homeTreeKey ?? station?.home_tree_key ?? card.home_tree_key
      ?? CONN.treeOf(station?.home ?? card.homeAddress ?? card.address);
    const hostKey = treeKey(host?.handle ?? host?.tree);
    const hostTreeId = host?.tree_id ?? state.treeMeta.get(hostKey)?.tree_id;
    const foreign = !missing && (station?.foreign ?? (homeTreeId && hostTreeId
      ? homeTreeId !== hostTreeId : Boolean(station && homeKey && hostKey && homeKey !== hostKey)));
    const treeStyleId = station?.treeStyleId !== undefined ? station.treeStyleId
      : station?.tree_style_id !== undefined ? station.tree_style_id : card.tree_style_id;
    const treeStyle = missing ? null : resolveTreeStyle({
      home_tree_id: homeTreeId, home_tree_key: homeKey,
      tree_style_id: treeStyleId,
      archive_revision: card.archive_revision ?? host?.archive_revision,
    });
    const role = station?.home_role ?? station?.role ?? card.home_role;
    const hue = treeHueOf(homeTreeId ?? homeKey, role, station?.hue ?? station?.home_hue ?? card.home_hue);
    const cardStyles = missing ? [] : resolveCardStyles(card, station);
    const surfaceStyle = cardStyles.find((style) => style.svg == null) ?? null;
    const cardSeals = cardStyles.filter((style) => style.svg != null && (!treeStyle || styleId(style) !== styleId(treeStyle)));
    return { cardSeals, surfaceStyle, cardStyles, treeStyle, homeKey, homeTreeId, hue, foreign, isRoot, missing,
      source: { card, host, station, isRoot, missing } };
  }

  function appearanceSignature(appearance) {
    const { cardStyles, treeStyle, homeKey, homeTreeId, hue, foreign, isRoot, missing } = appearance;
    return JSON.stringify([...cardStyles.map(styleSignature), styleSignature(treeStyle), homeKey, homeTreeId, hue, foreign, isRoot, missing]);
  }

  function appearanceIcon(style, className = 'zt-style-icon') {
    const icon = buildSafeSvg(style?.svg, styleId(style));
    return icon ? h('span', { class: className, role: 'img', 'aria-label': style.name, title: style.name }, icon) : null;
  }

  /**
   * A style's seal: a small box of its own on a card's top row, cut like the coordinate stamp
   * beside it. The edge colour draws the rim and the icon; with an edge, the fill colour fills the
   * box (gold on lapis, teal on sand); a style with one colour draws an outline seal on bare paper.
   */
  function styleSeal(style, className = 'zt-seal') {
    const icon = buildSafeSvg(style?.svg, styleId(style));
    if (!icon) return null;
    const edge = hexColor(style.edge);
    const fill = hexColor(style.fill);
    const ink = edge ?? fill;
    return h('span', {
      class: className, role: 'img', 'aria-label': style.name, title: style.name,
      style: ink ? `--seal-ink:${ink};--seal-body:${edge && fill ? fill : 'transparent'}` : null,
    }, icon);
  }

  /** The Home seal precedes the Card seals. The overflow badge names the full group. */
  function sealGroup(homeStyle, cardSeals, { maxCardSeals }) {
    const homeSealEl = homeStyle?.svg ? styleSeal(homeStyle, 'zt-seal zt-home-seal') : null;
    const visible = cardSeals.slice(0, maxCardSeals).map((style) => styleSeal(style, 'zt-seal zt-card-seal')).filter(Boolean);
    const hidden = cardSeals.length - Math.min(cardSeals.length, maxCardSeals);
    let more = null;
    if (hidden > 0) {
      const allNames = [homeStyle?.svg ? homeStyle.name ?? styleId(homeStyle) : null,
        ...cardSeals.map((style) => style.name ?? styleId(style))].filter(Boolean).join(', ');
      more = h('span', {
        class: 'zt-seal-more', role: 'img', text: `+${hidden}`, title: allNames, 'aria-label': `All seals: ${allNames}`,
      });
    }
    return homeSealEl || visible.length || more ? h('span', { class: 'zt-seals' }, homeSealEl, visible, more) : null;
  }

  const styleTooltips = new WeakMap();
  const cardFaces = new WeakMap();
  const treeSurfaces = new WeakMap();

  /**
   * These marks belong to the index card's face, independently of its layout and ruling. A Card
   * style with an icon is a seal on the card's top row, after its home tree's seal, and its colours
   * are the seal's; a Card style without an icon tints the face and draws the right edge bar.
   */
  function applyCardAppearance(el, paint, force = false) {
    const { cardSeals, surfaceStyle, cardStyles, treeStyle, homeTreeId, foreign, isRoot, hue, missing, source } = paint;
    if (state.appearance && source) {
      const { card, station } = source;
      const cardId = station?.card_id || station?.cardId || card.card_id;
      cardFaces.set(el, { cardId, homeTreeId, source });
      if (el.dataset.ztCardFace === undefined) el.dataset.ztCardFace = '';
    }
    const signature = appearanceSignature(paint);
    if (!force && el.dataset.appliedAppearanceSig === signature) return;
    el.dataset.appliedAppearanceSig = signature;
    el.dataset.appliedStyles = cardStyles.map(styleId).join(',');
    el.dataset.appliedTreeStyle = styleId(treeStyle) || '';
    const station = el.matches('.node.station');
    for (const key of ['--zt-fill', '--zt-edge', '--tree-h', '--tree-ink', '--tree-tint']) el.style.removeProperty(key);
    if (el.dataset.ztOrigin === '1') {
      el.style.removeProperty('background-color');
      el.style.removeProperty('position');
      delete el.dataset.ztOrigin;
    }
    delete el.dataset.styledFill;
    el.removeAttribute('aria-description');
    const tooltip = styleTooltips.get(el);
    if (tooltip && el.title === tooltip.styled) el.title = tooltip.original;
    styleTooltips.delete(el);
    el.querySelector(':scope > .zt-edge-bar')?.remove();
    const stripe = el.querySelector(':scope > .zt-origin-stripe');
    if (missing || !foreign) {
      stripe?.remove();
      el.style.removeProperty('--zt-origin-color');
    }
    el.querySelector('.zt-seals')?.remove();
    for (const pair of el.querySelectorAll('.zt-sealed')) pair.replaceWith(...pair.childNodes);
    if (missing) return;

    const fill = hexColor(surfaceStyle?.fill) || ((foreign || isRoot) && hexColor(treeStyle?.fill));
    const edge = hexColor(surfaceStyle?.edge);
    if (foreign) {
      el.style.setProperty('--tree-h', hue);
      el.style.setProperty('--tree-tint', automaticTreeInk);
      el.style.setProperty('--tree-ink', explicitTreeInk(treeStyle) ?? automaticTreeInk);
      if (!station) {
        el.dataset.ztOrigin = '1';
        if (el.matches('.card-head')) el.style.position = 'relative';
        if (!fill) {
          const stock = el.matches('.slip') ? 'color-mix(in srgb, var(--stock) 82%, var(--desk))' : 'var(--stock)';
          el.style.backgroundColor = `color-mix(in oklab, var(--tree-tint) var(--tree-stock), ${stock})`;
        }
      }
      el.style.setProperty('--zt-origin-color', 'var(--tree-ink)');
      if (!stripe) el.append(h('span', { class: 'zt-origin-stripe', 'aria-hidden': 'true' }));
    }
    if (fill) {
      el.style.setProperty('--zt-fill', fill);
      el.dataset.styledFill = '1';
    }
    if (edge) {
      el.style.setProperty('--zt-edge', edge);
      const bar = h('span', { class: 'zt-edge-bar', 'aria-hidden': 'true' });
      if (el.matches('.mbn-node')) bar.style.zIndex = 'auto';
      el.append(bar);
    }
    const maxCardSeals = el.matches('.node.slip, .mbn-node.shrunk') ? 1
      : el.matches('.node.near, .tcard, .mbn-node') ? 2
        : el.matches('.node.focus') ? 6 : Infinity;
    const seals = sealGroup(treeStyle, cardSeals, { maxCardSeals });
    if (seals) {
      const row = el.querySelector(':scope > :is(.top, .card-meta, .pullout-head, .sd-head) > :is(.addrs, .stamps), :scope > :is(.addrs, .stamps)');
      // Beside the coordinate row: the row redraws its own children when its places arrive.
      if (row?.parentElement?.matches('.card-meta')) {
        const pair = h('span', { class: 'zt-sealed' });
        row.before(pair);
        pair.append(seals, row);
      } else if (row) row.before(seals);
      else (el.querySelector(':scope > .mbn-head') ?? el).prepend(seals);
    }
    if (cardStyles.length) {
      el.setAttribute('aria-description', `Card styles: ${cardStyles.map((style) => style.name ?? styleId(style)).join(', ')}`);
    }
    if (surfaceStyle?.name) {
      const line = `Style: ${surfaceStyle.name}`;
      if (!el.title.split('\n').includes(line)) {
        const original = el.title;
        const styled = original ? `${original}\n${line}` : line;
        el.title = styled;
        styleTooltips.set(el, { original, styled });
      }
    }
  }

  function coordinateTree(c) {
    return c.home ? {
      tree: c.home_tree_key ?? c.tree, tree_id: c.home_tree_id ?? c.tree_id,
      home_role: c.home_role ?? c.tree_role, hue: c.home_hue ?? c.hue,
      tree_style_id: c.tree_style_id, archive_revision: c.archive_revision,
    } : {
      tree: c.tree, tree_id: c.tree_id, home_role: c.tree_role, hue: c.hue, missing: c.status === 'missing',
    };
  }

  function applyTreeInk(el, tree, decorate) {
    const key = tree.tree_id ?? tree.tree;
    const meta = state.treeMeta.get(key);
    const role = tree.home_role ?? tree.tree_role ?? tree.role ?? tree.kind ?? meta?.kind ?? CONN.roleOf(tree.tree);
    el.style.setProperty('--tree-h', treeHueOf(key, role, tree.hue ?? tree.home_hue));
    const style = resolveTreeStyle(tree);
    el.dataset.appliedTreeStyle = styleId(style) || '';
    const ink = explicitTreeInk(style);
    if (ink) el.style.setProperty('--tree-ink', ink);
    else el.style.removeProperty('--tree-ink');
    decorate?.(style, ink);
    treeSurfaces.set(el, { tree, decorate, treeId: tree.tree_id ?? meta?.tree_id });
    el.dataset.ztTreeSurface = '';
    return el;
  }

  function decorateTreeSurface(el, tree, label) {
    const accent = tree.kind === 'topic' ? '--topic' : '--lit';
    return applyTreeInk(el, tree, (style, ink) => {
      if (ink) el.style.setProperty(accent, ink);
      else el.style.removeProperty(accent);
      label.style.color = ink ?? '';
      label.querySelector('.zt-drawer-seal')?.remove();
      const seal = styleSeal(style, 'zt-seal zt-drawer-seal');
      if (seal) {
        seal.style.marginRight = '.25em';
        label.prepend(seal);
      }
    });
  }

  function repaintCardFace(el, { all, cardId, treeId, styleId: changedStyleId }) {
    const face = cardFaces.get(el);
    if (!face || !(all || changedStyleId || (cardId && face.cardId === cardId) || (treeId && face.homeTreeId === treeId))) return;
    const { card, ...options } = face.source;
    const paint = cardAppearance(card, options);
    if (changedStyleId && !all && el.dataset.appliedTreeStyle !== changedStyleId
      && !el.dataset.appliedStyles?.split(',').includes(changedStyleId)
      && !paint.cardStyles.some((style) => styleId(style) === changedStyleId)
      && styleId(paint.treeStyle) !== changedStyleId) return;
    applyCardAppearance(el, paint);
  }

  function repaintAppearance(change) {
    if (state.mode === 'map') map.repaintAppearance(change);
    // Faces keep their original identities even when another Card takes over their address.
    // Reader Markdown and the Table/boards' layout stay attached throughout the patch.
    for (const el of document.querySelectorAll('[data-zt-card-face]')) {
      if (!el.matches('.node') && !el.closest?.('[hidden]')) repaintCardFace(el, change);
    }
    if (change.all || change.treeId || change.styleId) {
      for (const el of document.querySelectorAll('[data-zt-tree-surface]')) {
        const surface = treeSurfaces.get(el);
        if (!surface || (el.closest?.('[hidden]') && !el.matches('.subtree-tab'))) continue;
        if (change.styleId && !change.all && el.dataset.appliedTreeStyle !== change.styleId
          && styleId(resolveTreeStyle(surface.tree)) !== change.styleId) continue;
        if (change.all || change.styleId || surface.treeId === change.treeId) applyTreeInk(el, surface.tree, surface.decorate);
      }
    }
  }

  function treeAppearanceSignature(tree) {
    return [styleSignature(resolveTreeStyle(tree)), treeHueOf(tree.tree_id ?? tree.tree, tree.kind ?? tree.tree_role, tree.hue), tree.can_style_tree];
  }

  const placesKey = (places, includeAppearance = true) => JSON.stringify(places.list.map((c) => [
    c.coord, c.id, c.home, c.current, c.gloss, c.tree, c.status, c.tree_id, c.home_tree_id, c.can_open,
    ...(includeAppearance ? [treeAppearanceSignature(coordinateTree(c))] : []),
  ]));

  function lookupNode(address) {
    if (!address) return undefined;
    const active = treeIsCurrent(state.prepared, cardRevision())
      ? state.prepared.byAddress.get(address) : undefined;
    const cached = cachedTree(addressTree(address), cardRevision())?.byAddress.get(address);
    return active || cached || state.resolvedCache.get(address) || state.overviewRoots.get(address);
  }

  function* localNodes() {
    yield* state.overviewRoots.values();
    yield* state.resolvedCache.values();
    for (const entry of preparedTrees.values()) {
      if (entry.generation === archiveReadGeneration && sameContentRevision(entry, cardRevision())) yield* entry.byAddress.values();
    }
    if (state.prepared?.generation === archiveReadGeneration && sameContentRevision(state.prepared, cardRevision())) {
      yield* state.prepared.byAddress.values();
    }
  }

  const plainSearch = (query) => api('search?q=' + enc(query) + '&mode=plain');

  /** The overview's tree fingerprints, tree -> print (null from a service that sends none). */
  const treePrints = (overview) => Object.fromEntries((overview.trees || []).map((tree) => [tree.tree, tree.fingerprint || null]));

  function ordinaryKinds(card) {
    const kinds = { ...card?.kinds };
    for (const at of card?.ordinary_and_term || []) kinds[at] ??= 'refers';
    return kinds;
  }

  // Card types: most Cards hold an idea; a Regular Card may record an event, state an empirical
  // finding, present a model, open a subject, or define a term (the sixth type, S14, #161: with no
  // term name a Term Card is a Term list, with a name it is that term's definition).
  const CARD_TYPES = {
    idea: { label: 'Idea', note: 'one idea or claim' },
    event: { label: 'Event', note: 'one real-world event: what, when, where, who, and the source' },
    finding: { label: 'Finding', note: 'one empirical result: what was measured, the data, the method, the result, its limits, and the source' },
    model: { label: 'Model', note: 'one whole model: its question and what it shows, or one part of it' },
    hub: { label: 'Hub', note: 'a way into one subject: its Cards in named groups, each with what it adds' },
    term: { label: 'Term', note: 'a Term list (no term name) or the definition of one named term' },
    cited: { label: 'Cited', note: 'a Cited list (the works a book cites) or one cited work under it' },
  };
  // A Hub Card is drawn as a guide card; its tab stands further left the wider its subject is.
  const HUB_LEVELS = {
    register: { label: 'register', note: 'the Workspace: key terms, each with one to three ways in' },
    field: { label: 'field', note: 'several Topic trees that share one subject' },
    topic: { label: 'topic', note: 'one Topic tree' },
    line: { label: 'line', note: 'one line of thought inside one tree' },
  };
  const hubClass = (card) => (card.type === 'hub' && HUB_LEVELS[card.level] ? ' hub-' + card.level : '');
  // A model is presented by its Model Card and by Model parts: filed under it or linked from it. A
  // part's facet is a short label its author chose; these common facets are only suggestions (mirrors
  // `COMMON_FACETS` in src/model.rs). An emphasis marks a part `core` or `aside`.
  const FACETS = {
    setting: { label: 'Setting', note: 'agents, assets, actions, and payoffs' },
    assumptions: { label: 'Assumptions', note: 'what the model assumes, and what each assumption buys' },
    timing: { label: 'Timing', note: 'the order of moves and who knows what when' },
    dynamics: { label: 'Dynamics', note: 'how the state evolves: laws of motion, best responses, feedback' },
    solution: { label: 'Solution', note: 'the equilibrium or optimum and how it is derived' },
    results: { label: 'Results', note: 'propositions and comparative statics' },
    intuition: { label: 'Intuition', note: 'why the results hold, in words' },
    limits: { label: 'Limits', note: 'where the model stops applying, and its critics' },
  };
  const EMPHASIS = {
    core: { label: 'Core', note: 'the heart of the model: read it first' },
    aside: { label: 'Aside', note: 'detail a reader may skip' },
  };
  // A Model Card carries its model's elaboration level (mirrors `Level` in src/model.rs): a concept
  // model is stated in words with no Derivation parts; a formal model is built self-sufficient.
  const LEVELS = {
    concept: { label: 'L1 concept', note: 'level 1, a concept model: the question, mechanism, and result in words; no Derivation parts' },
    formal: { label: 'L2 formal', note: 'level 2, a formal model: self-sufficient, built in order with Derivation parts for skipped steps' },
    empirical: { label: 'L3 实证', note: 'level 3, an empirical model: estimated from data; data, design, specifications, estimates with their uncertainty, and the tests behind them' },
  };
  // A Model Card may state one mathematical unit (mirrors `MathForm` in src/math.rs).
  const MATH_FORMS = {
    theory: { note: 'a Theory Card: the way into one theory; it takes in whole units in dependency order' },
    definition: { note: 'a definition: its examples, non-examples, and intuition give it meaning' },
    axiom: { note: 'an axiom: assumed, not proved' },
    theorem: { note: 'a theorem: a main result with its proof' },
    proposition: { note: 'a proposition: a result of the second rank' },
    lemma: { note: 'a lemma: a step that a proof cites; met just in time' },
    corollary: { note: 'a corollary: a result that follows from a theorem' },
  };
  /** How a facet reads: a common facet by its English name, any other label as written. */
  const facetLabel = (facet) => FACETS[facet]?.label || facet || '';
  /** Split a facet on its first `：` or `:` outside `$…$` math so `$f:X\to Y$` stays intact. */
  function splitFacetColon(text) {
    if (!text) return [''];
    let inMath = false;
    let escaped = false;
    for (let i = 0; i < text.length; i += 1) {
      const ch = text[i];
      if (ch === '$' && !escaped) {
        inMath = !inMath;
      } else if (!inMath && (ch === '：' || ch === ':')) {
        return [text.slice(0, i), text.slice(i + 1)];
      }
      escaped = ch === '\\' && !escaped;
    }
    return [text];
  }
  /** The rubber stamp an Event, Finding, Model, or Hub Card carries; Idea Cards carry none. A Model part's
   *  stamp names its facet; a core part's stamp carries a dot; a Model Card's names its level. */
  const typeStamp = (type, title, facet, emphasis, level, form) => {
    if (!CARD_TYPES[type] || type === 'idea') return null;
    const part = type === 'model' && facet;
    const lvl = type === 'model' ? !part && LEVELS[level] : type === 'hub' && HUB_LEVELS[level];
    // A Model Card that states a mathematical unit names its form, then its level.
    const unit = type === 'model' && !part && MATH_FORMS[form];
    if (unit) {
      return h('span', {
        class: 'type-stamp model form-' + form + (lvl ? ' level-' + level : ''),
        title: title || `${form} — ${unit.note}${lvl ? ` · ${lvl.note}` : ''}`,
        text: lvl ? `${form} · ${lvl.label}` : form,
      });
    }
    const note = part && [FACETS[facet]?.note, EMPHASIS[emphasis] && `${EMPHASIS[emphasis].label}: ${EMPHASIS[emphasis].note}`].filter(Boolean).join(' · ');
    return h('span', {
      class: 'type-stamp ' + type + (part ? ' part' : '') + (part && emphasis ? ' ' + emphasis : '') + (lvl ? ' level-' + level : ''),
      title: title || (part ? `Model part · ${facetLabel(facet)}${note ? ' — ' + note : ''}` : `${CARD_TYPES[type].label} Card — ${CARD_TYPES[type].note}${lvl ? ` · ${lvl.note}` : ''}`),
    }, part ? [type, ' · ', ...titleNodes(facet)] : lvl ? `${type} · ${lvl.label}` : type);
  };

  // ------------------------------------------------------------------ math
  // TeX renders with the bundled KaTeX: `$…$` and `$$…$$` in bodies arrive as math spans
  // from the server; titles are plain text, so their `$…$` runs are typeset here.
  const katexReady = () => typeof window.katex !== 'undefined';
  const MAX_KATEX = 2000;
  const katexCache = new Map();
  function typeset(root) {
    if (!katexReady()) return;
    for (const node of root.querySelectorAll('span.math-inline, span.math-display')) {
      if (node.dataset.typeset) continue;
      const tex = node.textContent;
      const displayMode = node.classList.contains('math-display');
      const key = (displayMode ? 'D:' : 'I:') + tex;
      try {
        let html = lruGet(katexCache, key);
        if (html === undefined) {
          html = window.katex.renderToString(tex, { displayMode, throwOnError: false, output: 'htmlAndMathml' });
          lruSet(katexCache, key, html, MAX_KATEX);
        }
        node.innerHTML = html;
        node.dataset.typeset = '1';
        node.title = tex;
      } catch { /* leave the TeX as text */ }
    }
  }
  const titleCache = new Map();
  /** A title or facet as nodes, with its `$…$` / `$$…$$` runs typeset (respecting `\$` escapes).
   *  Each distinct string is typeset and parsed once; later uses clone the parsed nodes (#240). */
  function titleNodes(text) {
    if (!text || !text.includes('$') || !katexReady()) return [text];
    let parsed = titleCache.get(text);
    if (parsed === undefined) {
      const escape = (value) => value.replace(/[&<>"]/g, (ch) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[ch]));
      const isEscaped = (at) => {
        let bs = 0;
        for (let k = at - 1; k >= 0 && text[k] === '\\'; k -= 1) bs += 1;
        return bs % 2 === 1;
      };
      let html = '';
      let i = 0;
      let plainStart = 0;
      while (i < text.length) {
        if (text[i] === '$' && !isEscaped(i)) {
          const dbl = text[i + 1] === '$';
          const delimLen = dbl ? 2 : 1;
          let j = i + delimLen;
          let close = -1;
          while (j < text.length) {
            if (text[j] === '$' && !isEscaped(j)) {
              if (dbl) {
                if (text[j + 1] === '$') { close = j; break; }
              } else if (text[j + 1] === '$') {
                break;
              } else if (j > i + 1) {
                close = j;
                break;
              }
            }
            j += 1;
          }
          if (close > i + delimLen) {
            if (i > plainStart) html += escape(text.slice(plainStart, i));
            const inner = text.slice(i + delimLen, close);
            try { html += window.katex.renderToString(inner, { throwOnError: false }); } catch { html += escape(text.slice(i, close + delimLen)); }
            i = close + delimLen;
            plainStart = i;
            continue;
          }
        }
        i += 1;
      }
      if (plainStart < text.length) html += escape(text.slice(plainStart));
      parsed = document.createElement('template');
      parsed.innerHTML = html;
      if (titleCache.size > 4000) titleCache.clear();
      titleCache.set(text, parsed);
    }
    return [...parsed.content.cloneNode(true).childNodes];
  }

  // ---------------------------------------------------------------- charts
  // A Card's HTML chart runs in a sandboxed frame served by `/chart/<id>`; it can only post
  // its height and the Card a reader clicked.
  const theme = () => (document.documentElement.dataset.theme === 'dark'
    || (!document.documentElement.dataset.theme && matchMedia('(prefers-color-scheme: dark)').matches) ? 'dark' : 'light');
  function wireCharts(root) {
    for (const frame of root.querySelectorAll('iframe.zt-chart-frame[data-chart]')) {
      const palette = theme();
      if (frame.dataset.chartTheme === palette) continue;
      frame.dataset.chartTheme = palette;
      if (PORTABLE) PORTABLE.fillChart(frame, palette);
      else frame.src = `/chart/${frame.dataset.chart}?theme=${palette}`;
    }
  }
  if (PORTABLE) {
    document.addEventListener('click', (event) => {
      const chip = event.target.closest?.('.zt-link.outside');
      if (chip) toast(chip.title || 'This Card is not in this portable export.', 'warn');
    });
  }
  window.addEventListener('message', (event) => {
    const data = event.data;
    if (!data || typeof data !== 'object') return;
    const frame = [...document.querySelectorAll('iframe.zt-chart-frame')].find((item) => item.contentWindow === event.source);
    if (!frame) return;
    const onSheet = frame.classList.contains('chart-sheet-frame');
    if (data.zt === 'height' && Number.isFinite(data.height)) {
      frame.style.height = Math.max(40, Math.min(4000, data.height)) + 'px';
      if (onSheet) chartSheet.sized();
      else { const figure = frame.closest('figure.zt-print'); if (figure) layoutPrint(figure); }
    } else if (data.zt === 'parts' && Array.isArray(data.parts)) {
      frame.ztParts = data.parts.slice(0, 12).filter((part) => part && Number.isFinite(part.top))
        .map((part) => ({ title: String(part.title || '').slice(0, 48), top: part.top, height: Number(part.height) || 0 }));
      if (onSheet) chartSheet.partsArrived(frame.ztParts);
      else { const figure = frame.closest('figure.zt-print'); if (figure) hintPrint(figure); }
    } else if (data.zt === 'hover' && onSheet) {
      chartSheet.hover(typeof data.target === 'string' ? data.target : null);
    } else if (data.zt === 'key' && onSheet && typeof data.key === 'string') {
      chartSheet.key(data.key);
    } else if (data.zt === 'go' && typeof data.target === 'string') {
      // A permanent handle (`~7`, `~7#4`, also from a `data-zt` attribute) is resolved by the route:
      // a promoted Card opens at its Topic home, a native Card at its home station.
      go(data.target, { requireTarget: true }).catch(fail);
    }
  });

  // ------------------------------------------------- chart prints and the chart sheet
  // In a Card a chart is a print: it is laid out at PRINT_WIDTH (or at the column's width when
  // that is wider) and scaled into the column, so the print keeps the layout the chart has on
  // the sheet. A click lifts the same chart onto the sheet, which covers the cabinet and the
  // stage and leaves the reader open beside it; Esc puts it back into its place in the Card.
  const PRINT_WIDTH = 860;
  const PRINT_BAR = 30;
  const printSizer = window.ResizeObserver ? new ResizeObserver((entries) => {
    for (const entry of entries) {
      if (!entry.target.isConnected) { printSizer.unobserve(entry.target); continue; }
      layoutPrint(entry.target);
    }
  }) : null;
  function layoutPrint(figure) {
    const frame = figure.querySelector('iframe.zt-chart-frame');
    const column = figure.clientWidth;
    if (!frame || !column) return;
    const width = Math.max(column, PRINT_WIDTH);
    const scale = column / width;
    figure.dataset.scale = String(scale);
    frame.style.width = width + 'px';
    frame.style.transform = scale < 1 ? `scale(${scale})` : '';
    const height = parseFloat(frame.style.height) || 160;
    figure.style.height = Math.ceil(height * scale) + PRINT_BAR + 'px';
  }
  function hintPrint(figure) {
    const frame = figure.querySelector('iframe.zt-chart-frame');
    const hint = figure.querySelector('.zt-print-hint');
    const count = frame && frame.ztParts ? frame.ztParts.length : 0;
    if (hint) hint.textContent = count > 1 ? `${count} parts · click a part to open it there` : '';
  }
  function printCharts(root) {
    for (const figure of root.querySelectorAll('figure.zt-chart')) {
      if (figure.classList.contains('zt-print') || figure.closest('.chart-sheet, .overlay')) continue;
      const frame = figure.querySelector('iframe.zt-chart-frame[data-chart]');
      if (!frame) continue;
      figure.classList.add('zt-print');
      figure.tabIndex = 0;
      figure.setAttribute('role', 'button');
      figure.setAttribute('aria-label', 'Enlarge the figure');
      frame.tabIndex = -1;
      figure.append(
        h('div', { class: 'zt-print-bar' }, h('b', { text: '⤢ Enlarge' }), h('span', { class: 'zt-print-hint' })),
        h('div', { class: 'zt-print-ghost' }, h('span', { text: 'On the large sheet · Esc puts it back' })),
      );
      figure.addEventListener('click', (event) => chartSheet.open(figure, partAt(figure, event)));
      figure.addEventListener('keydown', (event) => {
        if (event.key !== 'Enter' && event.key !== ' ') return;
        event.preventDefault();
        chartSheet.open(figure, 0);
      });
      layoutPrint(figure);
      if (printSizer) printSizer.observe(figure);
    }
  }
  /** The part of the print under a click, from the offsets the chart reported. */
  function partAt(figure, event) {
    const frame = figure.querySelector('iframe.zt-chart-frame');
    const parts = frame && frame.ztParts;
    if (!parts || parts.length < 2) return -1;
    const y = (event.clientY - frame.getBoundingClientRect().top) / (parseFloat(figure.dataset.scale) || 1);
    let found = 0;
    parts.forEach((part, index) => { if (y >= part.top - 4) found = index; });
    return found;
  }

  const chartSheet = (() => {
    let sheet = null;
    let scrim = null;
    let frame = null;
    let source = null;
    let parts = [];
    let part = -1;
    let zoom = 1;
    let fit = true;
    let closing = false;
    let lit = null;
    // The frame reports its full height once before it shows the chosen part; that one is skipped,
    // and the frame stays hidden behind "Loading" until it shows the part, so the sheet never flashes.
    let skipHeights = 0;
    let readyTimer = 0;
    const els = {};
    const reduce = () => matchMedia('(prefers-reduced-motion: reduce)').matches;
    const isOpen = () => Boolean(sheet && !sheet.hidden);

    function build() {
      const tool = (text, title, onclick) => h('button', { class: 'icon-btn chart-sheet-tool', title, 'aria-label': title, text, onclick });
      els.title = h('strong', {});
      els.tabs = h('div', { class: 'chart-sheet-tabs', role: 'tablist', 'aria-label': 'Parts of the figure' });
      els.zoom = h('span', { class: 'chart-sheet-zoom' });
      els.box = h('div', { class: 'chart-sheet-box' });
      els.wait = h('div', { class: 'chart-sheet-wait', text: 'Loading the figure…' });
      els.canvas = h('div', { class: 'chart-sheet-canvas' }, els.wait, els.box);
      els.keys = h('span', {}, h('kbd', { text: '←' }), ' ', h('kbd', { text: '→' }), ' parts');
      els.dots = h('span', { class: 'chart-sheet-dots' });
      sheet = h('section', { class: 'chart-sheet', role: 'dialog', 'aria-label': 'Figure', hidden: true },
        h('header', { class: 'chart-sheet-head' },
          h('div', { class: 'chart-sheet-title' }, h('span', { class: 'chart-sheet-eyebrow', text: 'Figure' }), els.title),
          els.tabs,
          h('div', { class: 'chart-sheet-tools' },
            tool('−', 'Zoom out (−)', () => step(1 / 1.2)),
            els.zoom,
            tool('+', 'Zoom in (+)', () => step(1.2)),
            tool('⤢', 'Fit (0)', () => { fit = true; layout(); }),
            h('span', { class: 'chart-sheet-sep' }),
            tool('✕', 'Back to the Card (Esc)', () => close()))),
        els.canvas,
        h('footer', { class: 'chart-sheet-foot' },
          h('span', { text: 'Hover a box to light its Link in the Card · click a box to open its Card in the reader' }),
          els.keys,
          h('span', {}, h('kbd', { text: 'Esc' }), ' back'),
          els.dots));
      scrim = h('div', { class: 'chart-scrim', hidden: true, onclick: () => close() });
      document.body.append(scrim, sheet);
      els.canvas.addEventListener('wheel', (event) => {
        if (!event.ctrlKey) return;
        event.preventDefault();
        step(event.deltaY < 0 ? 1.1 : 1 / 1.1);
      }, { passive: false });
      const replace = () => { if (isOpen()) { place(); layout(); } };
      window.addEventListener('resize', replace);
      window.visualViewport?.addEventListener('resize', replace);
      window.addEventListener('keydown', (event) => {
        if (!isOpen() || state.editing || event.ctrlKey || event.metaKey || event.altKey) return;
        if (event.key !== 'Escape' && isTyping(event.target)) return;
        if (key(event.key)) { event.preventDefault(); event.stopPropagation(); }
      }, true);
      // A Link in a Card lights the boxes of its Card on the sheet.
      document.addEventListener('mouseover', (event) => {
        if (!isOpen() || !frame) return;
        const chip = event.target.closest?.('a.zt-link[data-target]');
        const target = chip ? (chip.dataset.canonical || chip.dataset.target) : null;
        if (target === lit) return;
        lit = target;
        frame.contentWindow?.postMessage({ zt: 'hl', target }, '*');
      });
    }

    /** The sheet covers the cabinet and the stage; the reader stays open. A phone gets the screen. */
    function place() {
      const reader = document.querySelector('.reader');
      const top = document.querySelector('.topbar')?.getBoundingClientRect().bottom || 0;
      const box = reader ? reader.getBoundingClientRect() : null;
      const narrow = innerWidth <= 760 || !box || box.left < 360;
      // On a phone the layout viewport can be wider than the screen: fill what the reader sees.
      const seen = window.visualViewport || { offsetLeft: 0, offsetTop: 0, width: innerWidth, height: innerHeight };
      const right = narrow ? innerWidth : box.left;
      Object.assign(sheet.style, narrow
        ? { left: seen.offsetLeft + 'px', top: seen.offsetTop + 'px', width: seen.width + 'px', height: seen.height + 'px' }
        : { left: '12px', top: top + 12 + 'px', width: right - 24 + 'px', height: innerHeight - top - 24 + 'px' });
      sheet.classList.toggle('full', narrow);
      Object.assign(scrim.style, narrow
        ? { left: '0px', top: '0px', width: innerWidth + 'px', height: innerHeight + 'px' }
        : { left: '0px', top: top + 'px', width: right + 'px', height: innerHeight - top + 'px' });
    }

    function layout() {
      if (!frame) return;
      const style = getComputedStyle(els.canvas);
      const padX = parseFloat(style.paddingLeft) + parseFloat(style.paddingRight);
      const padY = parseFloat(style.paddingTop) + parseFloat(style.paddingBottom);
      const base = Math.min(Math.max(300, els.canvas.clientWidth - padX), 1100);
      const room = els.canvas.clientHeight - padY;
      const height = parseFloat(frame.style.height) || 400;
      frame.style.width = base + 'px';
      // Fit fills the width; a tall part shrinks to the height, but never below 75%, so text stays readable.
      if (fit) zoom = Math.max(0.75, Math.min(1, room / height));
      frame.style.transform = zoom === 1 ? '' : `scale(${zoom})`;
      els.box.style.width = base * zoom + 'px';
      els.box.style.height = height * zoom + 'px';
      els.zoom.textContent = Math.round(zoom * 100) + '%';
    }

    function step(factor) {
      fit = false;
      zoom = Math.min(3, Math.max(0.4, zoom * factor));
      layout();
    }

    function renderTabs() {
      const many = parts.length > 1;
      els.tabs.hidden = !many;
      els.keys.hidden = !many;
      els.dots.hidden = !many;
      els.tabs.replaceChildren(...(many ? parts.map((one, index) => h('button', {
        role: 'tab', 'aria-selected': String(index === part), text: one.title || `Part ${index + 1}`,
        onclick: () => show(index),
      })) : []));
      els.dots.replaceChildren(...(many ? parts.map((_, index) => h('i', { class: index === part ? 'on' : '' })) : []));
    }

    function show(index) {
      if (parts.length < 2) { part = -1; return; }
      part = (index + parts.length) % parts.length;
      frame?.contentWindow?.postMessage({ zt: 'part', index: part }, '*');
      fit = true;
      els.canvas.scrollTo(0, 0);
      renderTabs();
    }

    function open(figure, index) {
      if (!sheet) build();
      const print = figure.querySelector('iframe.zt-chart-frame[data-chart]');
      if (!print || closing) return;
      if (isOpen() && source === figure) { show(index); return; }
      lit = null;
      clearLit();
      if (source) source.classList.remove('lifted');
      source = figure;
      parts = print.ztParts || [];
      part = parts.length > 1 ? Math.max(0, index) : -1;
      fit = true;
      const title = figure.closest('.card')?.querySelector('h1.title');
      els.title.textContent = title ? title.textContent.trim() : 'Figure';
      frame = h('iframe', { class: 'zt-chart-frame chart-sheet-frame loading', title: 'Figure', dataset: { chart: print.dataset.chart } });
      frame.style.height = print.style.height;
      els.box.replaceChildren(frame);
      els.wait.hidden = false;
      skipHeights = 0;
      clearTimeout(readyTimer);
      readyTimer = setTimeout(ready, 12000);
      wireCharts(els.box);
      renderTabs();
      const wasOpen = isOpen();
      sheet.hidden = false;
      scrim.hidden = false;
      place();
      layout();
      figure.classList.add('lifted');
      document.body.classList.add('chart-sheet-open');
      if (!wasOpen) flip(figure.getBoundingClientRect(), false, () => sheet.focus?.());
    }

    function close() {
      if (!isOpen() || closing) return;
      closing = true;
      lit = null;
      clearLit();
      document.body.classList.remove('chart-sheet-open');
      const back = source && source.isConnected ? source.getBoundingClientRect() : null;
      flip(back, true, () => {
        sheet.hidden = true;
        scrim.hidden = true;
        sheet.classList.remove('anim');
        sheet.style.transform = '';
        sheet.style.opacity = '';
        frame?.remove();
        frame = null;
        if (source && source.isConnected) {
          source.classList.remove('lifted');
          source.focus({ preventScroll: true });
        }
        source = null;
        closing = false;
      });
    }

    /** The sheet grows out of the print and shrinks back into it, so the eye follows one object. */
    function flip(rect, reverse, done) {
      const end = sheet.getBoundingClientRect();
      sheet.classList.remove('anim');
      const plain = !rect || !rect.width || reduce();
      const from = plain ? 'none' : `translate(${rect.left - end.left}px, ${rect.top - end.top}px) scale(${rect.width / end.width}, ${rect.height / end.height})`;
      sheet.style.transform = reverse ? 'none' : from;
      sheet.style.opacity = reverse ? '1' : (plain ? '0' : '.5');
      sheet.getBoundingClientRect();
      sheet.classList.add('anim');
      sheet.style.transform = reverse ? from : 'none';
      sheet.style.opacity = reverse ? (plain ? '0' : '.2') : '1';
      setTimeout(done, plain ? 220 : 360);
    }

    function ready() {
      clearTimeout(readyTimer);
      frame?.classList.remove('loading');
      els.wait.hidden = true;
    }

    function clearLit() {
      for (const one of document.querySelectorAll('a.zt-link.zt-lit')) one.classList.remove('zt-lit');
    }

    function key(name) {
      if (name === 'Escape') { close(); return true; }
      if (name === 'ArrowRight' && parts.length > 1) { show(part + 1); return true; }
      if (name === 'ArrowLeft' && parts.length > 1) { show(part - 1); return true; }
      if (name === '+' || name === '=') { step(1.2); return true; }
      if (name === '-') { step(1 / 1.2); return true; }
      if (name === '0') { fit = true; layout(); return true; }
      return false;
    }

    return {
      open,
      close,
      isOpen,
      key: (name) => { if (isOpen()) key(name); },
      sized() {
        if (!isOpen()) return;
        layout();
        if (skipHeights > 0) skipHeights--;
        else ready();
      },
      partsArrived(list) {
        parts = list;
        if (parts.length < 2) part = -1;
        else if (part < 0 || part >= parts.length) part = 0;
        skipHeights = part >= 0 ? 1 : 0;
        if (part >= 0) frame?.contentWindow?.postMessage({ zt: 'part', index: part }, '*');
        renderTabs();
      },
      /** A box hovered on the sheet lights the same Link in every Card on screen. */
      hover(target) {
        clearLit();
        if (!target) return;
        for (const one of document.querySelectorAll('.card .md a.zt-link[data-target]')) {
          if ((one.dataset.canonical || one.dataset.target) === target) one.classList.add('zt-lit');
        }
      },
    };
  })();

  function setWorkspace(id, { toRoot } = {}) {
    if (!WORKSPACES[id]) throw new Error(`unknown workspace \`${id}\`; expected human or agent`);
    state.workspace = id;
    store.set('zt-workspace', id);
    if (toRoot) go(null);
  }

  // --------------------------------------------------------------- commands
  // Same vocabulary and availability as the terminal Session.
  const COMMANDS = [
    ['go [<target>]', 'go to a Location, Citation key, handle (~7#4), Coordinate, or place:<id>; bare go returns to ROOT', 'always'],
    ['root', 'return to ROOT', 'always'],
    ['ws [<workspace>]', 'list workspaces, or switch to the human or agent workspace ROOT', 'always'],
    ['up', 'go to the parent card; a tree root goes to ROOT', 'card'],
    ['back', 'go back to the card you were at before', 'always'],
    ['fwd', 'go forward again to the card you went back from', 'always'],
    ['ls', 'list Topics and Literature at ROOT, or the current tree', 'always'],
    ['t <title>', 'create a Topic in the current workspace', 'always'],
    ['l', 'create a Literature Card in the current workspace from one BibTeX entry', 'always'],
    ['n', 'create the direct successor', 'direct'],
    ['b', 'create the next side successor', 'side'],
    ['e', 'edit the current card', 'card'],
    ['reply', 'answer the open agent Card with a human Card: 印证/反驳/放宽/对应 then [[the agent card]]', 'agent-card'],
    ['ask [<question>]', 'ask the box: the cards that answer a question lie on a temporary Table until you Keep or Cancel them', 'always'],
    ['del', 'delete the current card and its successors', 'delete'],
    ['ins', "insert a new card in the current card's place; it and its successors move down", 'filing-regular'],
    ['mv [alone] <new-location>', 'move the current card and its successors (alone: only the card; its chain closes up)', 'filing-regular'],
    ['mv [alone] before <location>', "move the current card into another card's place; that card moves down", 'filing-regular'],
    ['ty <idea|event|finding|model|hub|term|cited> [<facet|name>]', 'make the current card an Idea, Event, Finding, Model, Hub, Term, or Cited Card; a facet (any short label, e.g. setting, dynamics, 均衡) makes it a Model part; a name makes a Term Card that term\'s definition (none: a Term list)', 'regular'],
    ['lv <level|none>', 'set the level of the current Model Card (concept, formal or empirical) or Hub Card (line, topic, field, or register)', 'regular'],
    ['lt <history|economics|mathematics|others>', 'set the Literature type of the current Literature Card', 'tree-root'],
    ['mf <form|none>', 'set the Math form of the current Model Card: theory, definition, axiom, theorem, proposition, lemma, or corollary', 'regular'],
    ['export [<tree>]', 'write a tree as a portable folder: its data and this GUI, which read with no service (default: the open tree)', 'always'],
    ['stats', 'count cards by kind', 'always'],
    ['status', 'show service status', 'always'],
    ['lsbk', 'list broken links', 'always'],
    ['help', 'show the commands available here', 'always'],
    ['q', 'close this window (the GUI keeps running with the service)', 'always'],
  ];
  function actionSubject() {
    if (state.navigation?.pending || state.stationPending || state.routeHash !== location.hash) return { kind: 'pending' };
    const card = state.card;
    const station = currentCoordinate();
    if (station && (state.activeCoordId || state.conn || state.unmappedStation)) {
      const connection = !!state.conn || (state.unmappedStation != null && state.readerHost?.role === 'connection');
      return { kind: 'coordinate', station, card, connection };
    }
    return card ? { kind: 'card', card, station } : { kind: 'root' };
  }

  const stationCommands = new Set(['n', 'b', 'del']);
  const filingCommands = new Set(['ins', 'mv', 'in', 'out', 'ord', 'del']);
  function available(scope) {
    const { card, station, connection } = actionSubject();
    if (scope === 'always') return true;
    if (connection && (scope === 'direct' || scope === 'delete')) return true;
    if (connection && scope === 'side') return station.edge !== 'root';
    if (!card) return false;
    if (scope === 'agent-card') return card.workspace === 'agent';
    if (scope === 'delete') return station?.is_filing !== false;
    if (scope === 'filing-regular') return station?.is_filing !== false && !connection && card.context === 'regular';
    if (scope === 'side') return card.context === 'regular';
    return scope === 'card' || scope === 'direct' || scope === card.context;
  }
  // A command of a reader feature the service has off (`ask`, `reply`) is not offered (S28, #121).
  const offered = (syntax, scope) => available(scope)
    && ZtFeatures.allows(state.features, ZtFeatures.forCommand(syntax.split(' ')[0]));

  async function runCommand(line) {
    const parts = line.trim().split(/\s+/).filter(Boolean);
    const [name, ...rest] = parts;
    if (!name) return;
    const feature = ZtFeatures.forCommand(name);
    if (!ZtFeatures.allows(state.features, feature)) throw new Error(ZtFeatures.offNote(feature));
    const subject = actionSubject();
    const card = subject.card;
    const needCard = () => {
      if (subject.kind === 'pending') throw new Error('Wait for the reader to finish opening the location');
      if (!card) throw new Error(`${name} needs a Card; use go <target> first`);
    };
    // At a station, n, b and del act on the station, under its rules, as its buttons and keys do.
    if (subject.connection && stationCommands.has(name)) return stationCommand(name, rest, subject.station);
    if ((subject.connection || subject.station?.is_filing === false) && filingCommands.has(name)) {
      throw new Error('Open the Card at its Filing Coordinate to change its place in the tree');
    }
    if (name === 'e' && subject.connection && !subject.station.can_edit_card) throw new Error('This Card is read-only here');
    // S05 (#128): a write word on a Card whose Lock state refuses it says why before its own usage
    // check; the write's function checks the same gate again.
    if (card) {
      if (state.card && ZtLock.COMMAND_WRITES[name]) gateWrite(state.card, ZtLock.COMMAND_WRITES[name]);
    }
    switch (name) {
      case 'q': return quit();
      case 'export': {
        if (rest.length > 1) throw new Error('usage: export [<tree>]');
        if (!rest.length) needCard();
        return exportTree(rest[0] || card.tree);
      }
      case 'root': return go(null);
      case 'back':
        if (rest.length) throw new Error('usage: back');
        return nav.back();
      case 'fwd':
        if (rest.length) throw new Error('usage: fwd');
        return nav.forward();
      case 'ws':
        if (rest.length > 1) throw new Error('usage: ws [<workspace>]');
        if (!rest.length) return showWorkspaces();
        return setWorkspace(rest[0] === 'ai' ? 'agent' : rest[0].toLowerCase(), { toRoot: true });
      case 'go':
        if (rest.length > 1) throw new Error('usage: go [<target>]');
        return go(rest[0], { requireTarget: true });
      case 'up':
        if (rest.length) throw new Error('usage: up');
        if (subject.kind === 'coordinate') {
          const parent = coordParent(subject.station);
          return parent ? openStation(parent) : go(null);
        }
        return card ? go(card.parent?.address || null) : undefined;
      case 'ls':
        if (!card && subject.kind !== 'coordinate') { openRail(true); return; }
        setMode('map'); return fitView();
      case 't': return newCard('topic', rest.join(' '));
      case 'l': return newLiterature();
      case 'n': needCard(); return newCard('direct');
      case 'b':
        needCard();
        if (card.context !== 'regular') throw new Error(`side successors cannot start from a ${card.kind === 'literature' ? 'Literature' : 'Topic'} Card`);
        return newCard('side');
      case 'e': needCard(); return editCard();
      case 'reply': needCard(); return replyTo(card);
      case 'ask': return askBox(rest.join(' '));
      case 'del': {
        needCard();
        if (rest[0]?.includes('..')) {
          const [from, through] = rest[0].split('..');
          const span = { from: from || card.address, through: through || from || card.address };
          if (rest[1] === 'into' && rest[2]) span.into = rest[2];
          else if (rest.length !== 1) throw new Error('usage: del [<from>]..<through> [into <location>]');
          return applyTree(`Delete ${span.from}..${span.through}`, [{ tool: 'delete_span', arguments: span }]);
        }
        return deleteCard();
      }
      case 'ins': needCard(); return insertCard();
      // Span and outline commands (S7, #235): the same words as the terminal Session; each sends one
      // batch and confirms its composed plan with `apply`.
      case 'in': case 'out': {
        needCard();
        const through = rest[0]?.startsWith('..') ? rest[0].slice(2) : card.address;
        return outline(name === 'in' ? 'indent' : 'outdent', through);
      }
      case 'ord': {
        needCard();
        const parent = card.address;
        if (rest[0] === 'side' && rest.length > 1) return applyTree(`Reorder ${parent}`, [{ tool: 'reorder', arguments: { parent, side: rest.slice(1) } }]);
        if (rest[0] === 'direct' && rest.length > 1) {
          const direct = rest.slice(1).map((span) => (span.includes('..') ? span.split('..') : [span]));
          return applyTree(`Reorder ${parent}`, [{ tool: 'reorder', arguments: { parent, direct } }]);
        }
        throw new Error('usage: ord side <card> <card> ... | ord direct <from>..<through> ...');
      }
      case 'mv': {
        needCard();
        if (rest[0]?.includes('..')) {
          const [from, through] = rest[0].split('..');
          const key = { after: 'after', side: 'side_of', before: 'before' }[rest[1]];
          if (!key || rest.length !== 3) throw new Error('usage: mv [<from>]..<through> after|side|before <location>');
          const span = { from: from || card.address, through: through || from || card.address };
          return applyTree(`Move ${span.from}..${span.through}`, [{ tool: 'move_span', arguments: { ...span, [key]: rest[2] } }]);
        }
        const alone = rest[0] === 'alone';
        const args = alone ? rest.slice(1) : rest;
        if (args.length === 2 && args[0] === 'before') return moveCard({ before: args[1] }, alone);
        if (args.length === 1 && args[0] !== 'before') return moveCard({ to: args[0] }, alone);
        throw new Error('usage: mv [alone] <new-location> | mv [alone] before <location>');
      }
      case 'ty':
        needCard();
        if (rest.length < 1) throw new Error('usage: ty <idea|event|finding|model|hub|term|cited> [<facet|name>]');
        // A facet or a term name is the rest of the line, so it may hold spaces.
        return setCardType(rest[0].toLowerCase(), rest.slice(1).join(' '));
      case 'lv': {
        needCard();
        if (rest.length !== 1) throw new Error('usage: lv <level|none>');
        gateWrite(state.card, 'level');
        const none = rest[0] === 'none';
        const result = await api('edit', { at: card.address, level: none ? '' : rest[0] });
        return afterChange(result.address, none ? `${result.address} has no level` : `${result.address} is a ${rest[0]} ${card.type === 'hub' ? 'hub' : 'model'}`, result);
      }
      case 'lt':
        needCard();
        if (rest.length !== 1) throw new Error('usage: lt <history|economics|mathematics|others>');
        return setLiteratureType(card.address, rest[0].toLowerCase());
      case 'mf': {
        needCard();
        if (rest.length !== 1) throw new Error('usage: mf <form|none>');
        gateWrite(state.card, 'form');
        const none = rest[0] === 'none';
        const result = await api('edit', { at: card.address, form: none ? '' : rest[0] });
        return afterChange(result.address, none ? `${result.address} states no mathematical unit` : `${result.address} is a ${rest[0]}`, result);
      }
      case 'stats': {
        const s = state.overview.stats;
        return toast(`total: ${s.total}\ntopics: ${s.topics}\nregular: ${s.regular}\nliterature: ${s.literature}`);
      }
      case 'status':
        return toast(`state: up\narchive_root: ${state.overview.archive_root}\ncards: ${state.overview.stats.total}`);
      case 'lsbk': return showBroken();
      case 'help': return showHelp();
      default:
        throw new Error(`unknown session command: ${name}`);
    }
  }

  // ------------------------------------------------- Connection trees (关联树)
  // docs/multi-tree-coordinates-proposal.md §9.1. A station is one occurrence of a Card in a
  // Connection tree (or beside a Topic Card); its route is its placement ID (`#/place/<id>`), so a
  // reorganized tree never sends the reader to another Card. The page writes as the owner through
  // `/api/connection` with the MCP tool names; a plan answer asks for its confirmation word.
  const CONN = window.ZtConnections;
  const coordId = (row) => row?.coord_id || row?.placement_id;
  const canEditCoordinate = (row) => row?.can_edit_coordinate ?? row?.can_edit_placement;
  const coordParent = (row) => row.parent_coord_id ?? row.parent_id;
  const coordinateRows = (answer) => answer?.coordinates || answer?.placements || [];
  const currentCoordinate = () => state.conn?.station || state.unmappedStation
    || state.byCoordId.get(state.activeCoordId || state.tree?.byCoord?.get(state.card?.address));
  const currentCoordId = () => coordId(currentCoordinate()) ?? state.activeCoordId ?? null;
  const missingCoordinate = () => {
    const row = state.byCoordId.get(state.activeCoordId);
    return row?.status === 'missing' ? row : null;
  };

  function coordinateOutline(tree) {
    return tree.outline ?? ZtLayout.outline((tree.cards || []).map((card) =>
      card.ordinary_and_term?.length ? { ...card, kinds: ordinaryKinds(card) } : card), tree.root);
  }

  function setMapTree(entry) {
    if (!entry) map.reset();
    state.prepared = entry;
    state.tree = entry?.preparedTree ?? null;
    state.byCoordId = entry?.byCoordId || new Map();
    state.coordinatesByCard = entry?.coordinatesByCard || new Map();
    state.outline = entry?.outline ?? null;
  }

  function prepareTree(rawTree, fingerprint = rawTree.fingerprint, generation = archiveReadGeneration) {
    const preparedTree = cardMap(rawTree);
    const outline = coordinateOutline(preparedTree);
    const { byCoordId = new Map(), byCoord = new Map(), byHome = new Map(), coordinatesByCard = new Map(),
      filingByCardId, directOf, sidesOf, incidentEdges } = outline;
    const role = rawTree.role ?? rawTree.kind ?? rawTree.tree_role ?? preparedTree.kind;
    const crossIndex = rawTree.crossings ? CONN.crossingIndex(rawTree.crossings) : null;
    const byAddress = new Map();
    const inboundOf = new Map();
    const termInboundOf = new Map();
    const localInbound = new Map();
    const childrenOf = new Map();
    const append = (index, key, item) => {
      if (!index.has(key)) index.set(key, []);
      index.get(key).push(item);
    };
    for (const card of rawTree.cards || []) {
      if (role === 'connection' && byCoordId.size && !byCoordId.get(byHome.get(card.address))?.is_filing) continue;
      const node = card.ordinary_and_term?.length ? { ...card, kinds: ordinaryKinds(card) } : card;
      byAddress.set(node.address, node);
      const split = ZtLayout.edgeSplit(node, true);
      for (const target of split.links) append(inboundOf, target, node.address);
      for (const target of split.terms) append(termInboundOf, target, node.address);
      if (node.parent && node.edge !== 'root') append(childrenOf, node.parent, node);
    }
    if (role !== 'connection') {
      for (const [id, node] of outline.card) {
        const home = node.homeAddress ?? node.address;
        if (byHome.has(home) && byHome.get(home) !== id) continue;
        for (const target of node.links || []) {
          const address = outline.card.get(target)?.homeAddress ?? target;
          if (!localInbound.has(address)) localInbound.set(address, new Set());
          localInbound.get(address).add(id);
        }
      }
    }
    return {
      treeId: rawTree.tree, treeUuid: rawTree.tree_id, role, archive_revision: rawTree.archive_revision,
      content_revision: contentRevisionOf(rawTree),
      fingerprint, generation, rootCoordId: rawTree.root_coord_id ?? outline.root,
      rawTree, preparedTree: { ...preparedTree, crossIndex, crossIndexOf: rawTree.crossings },
      outline, byCoordId, byCoord, byHome, coordinatesByCard, filingByCardId,
      byAddress, directOf, sidesOf, incidentEdges, crossIndex, inboundOf, termInboundOf, localInbound, childrenOf,
    };
  }

  function treeIsCurrent(entry, revision) {
    if (entry?.generation !== archiveReadGeneration) return false;
    const summary = state.overviewTreesById.get(entry.treeUuid ?? entry.treeId);
    const listed = state.connectionTreesById.get(entry.treeUuid ?? entry.treeId);
    const treeRev = Math.max(summary?.tree_rev ?? -1, listed?.tree_rev ?? -1);
    if (entry.rawTree.tree_rev != null && treeRev >= 0) return entry.rawTree.tree_rev >= treeRev;
    return sameContentRevision(entry, revision) && sameContentRevision(entry, cardRevision());
  }

  function cachedTree(id, revision) {
    const entry = preparedTrees.get(id);
    return treeIsCurrent(entry, revision) ? entry : null;
  }

  async function readTree(id, revision, signal, overview = state.overview, options = {}) {
    const generation = archiveReadGeneration;
    requireCoherent(!signal?.aborted);
    if (options.fresh) preparedTrees.delete(id);
    const cached = cachedTree(id, revision);
    if (cached) return { ...lruGet(preparedTrees, id), fromCache: true };
    const path = 'tree?id=' + enc(id);
    const connection = CONN.roleOf(id) === 'connection';
    let rawTree = connection
      ? await api(path + '&view=stations', undefined, signal).catch((error) => {
        const legacy = error.status === 400 && /unknown tree view/i.test(error.message);
        if (!legacy && !(PORTABLE && [404, 409].includes(error.status))) throw error;
        requireCoherent(generation === archiveReadGeneration && !signal?.aborted);
        return readLegacyConnectionTree(id, signal, generation);
      })
      : await api(path, undefined, signal);
    // Older responders can ignore the view parameter and return an address-only tree.
    if (connection && !Array.isArray(rawTree.coordinates)) {
      requireCoherent(generation === archiveReadGeneration && !signal?.aborted);
      rawTree = await readLegacyConnectionTree(id, signal, generation);
    } else if (!PORTABLE && connection && rawTree.next_cursor) {
      rawTree = await completeConnectionTree(id, rawTree, signal, generation);
    }
    requireCoherent(generation === archiveReadGeneration && !signal?.aborted);
    const contentRevision = contentRevisionOf(rawTree);
    const expected = options.stagedCatalog ? overviewContentRevision(overview) : cardRevision();
    // Stamped trees are checked against their selected Card or station after the reads return.
    requireCoherent(!archiveResetMoved(rawTree) && (rawTree.tree_rev != null || options.readerMap
      || sameContentRevision(rawTree, expected)));
    const catalog = overviewContentRevision(state.overview) === contentRevision ? state.overview : overview;
    const fingerprint = rawTree.fingerprint ?? (overviewContentRevision(catalog) === contentRevision
      ? catalog?.trees?.find((tree) => tree.tree === rawTree.tree)?.fingerprint : null) ?? null;
    const key = rawTree.tree;
    const current = preparedTrees.get(key);
    if (!options.fresh && treeIsCurrent(current, revision) && current.treeUuid === rawTree.tree_id
      && (rawTree.tree_rev != null ? current.rawTree.tree_rev === rawTree.tree_rev : sameContentRevision(current, contentRevision))) {
      return { ...current, fromCache: true };
    }
    const entry = prepareTree(rawTree, fingerprint, generation);
    cachePreparedTree(entry);
    return { ...entry, fromCache: false };
  }

  function cachePreparedTree(entry) {
    if (treeIsCurrent(entry, cardRevision())
      && !cachedTree(entry.treeId, cardRevision())) {
      lruSet(preparedTrees, entry.treeId, entry, MAX_PREPARED_TREES);
      rememberTreeResponse(entry.rawTree);
    }
  }

  function hydrateHome(row, homes) {
    const home = row.home_tree_id && homes?.[row.home_tree_id];
    if (!home) return;
    if (row.home_tree_key === undefined) row.home_tree_key = home.key;
    if (row.home_role === undefined) row.home_role = home.role;
    if (row.home_hue === undefined) row.home_hue = home.hue;
    if (row.can_style_tree === undefined) row.can_style_tree = home.can_style_tree;
  }

  function normalizeCoordinateTree(tree, summaries) {
    const byCoordId = new Map();
    const role = tree.role ?? tree.kind ?? tree.tree_role;
    let mounted = 0, native = 0;
    for (const row of tree.coordinates) {
      hydrateHome(row, tree.homes);
      if (tree.homes && row.can_edit_coordinate === undefined && tree.can_edit_coordinate !== undefined) {
        row.can_edit_coordinate = tree.can_edit_coordinate;
      }
      const id = coordId(row);
      row.coord_id = row.placement_id = id;
      row.parent_coord_id = row.parent_id = coordParent(row) ?? null;
      row.slot = row.ordinal = row.slot ?? row.ordinal ?? null;
      row.can_edit_coordinate = row.can_edit_placement = canEditCoordinate(row) ?? tree.can_edit_coordinate;
      row.host = row.tree = tree.tree;
      row.tree_id = tree.tree_id;
      row.tree_role = role;
      row.host_workspace = tree.workspace;
      row.home_address ??= row.address;
      row.title ??= summaries?.get(row.home_address)?.title ?? row.home_address;
      row.status ??= 'live';
      row.is_filing ??= row.edge === 'root' || row.origin === 'native';
      row.isFiling = row.is_filing;
      row.bookmark = 'place:' + id;
      row.citation = row.status !== 'live' ? null
        : row.handle ? `[[${row.handle}]]` : row.citation ?? `[[${row.home_address}]]`;
      if (row.edge === 'root') tree.root_coord_id ??= id;
      else if (row.is_filing) native++;
      else mounted++;
      byCoordId.set(id, row);
    }
    tree.placements = tree.coordinates;
    tree.root_placement_id = tree.root_coord_id ?? tree.root_placement_id;
    tree.connections ??= [];
    if (role === 'connection') {
      tree.mounted ??= mounted;
      tree.native ??= native;
      tree.counts = `${tree.mounted} mounted · ${tree.native} native · ${tree.connections.length} connections`;
    }
    const endpoint = (id) => {
      const row = byCoordId.get(id);
      return row && { coord_id: id, placement_id: id, coord: row.coord, card_id: row.card_id, title: row.title, status: row.status };
    };
    for (const edge of tree.connections) {
      edge.from = typeof edge.from === 'object' && edge.from ? edge.from : endpoint(edge.from_coord_id ?? edge.from_placement_id ?? edge.from);
      edge.to = typeof edge.to === 'object' && edge.to ? edge.to : endpoint(edge.to_coord_id ?? edge.to_placement_id ?? edge.to);
      edge.sentence ??= CONN.sentence(edge);
      edge.provenance ??= `In this tree · ${tree.tree}`;
    }
  }

  function cardMap(tree) {
    const host = tree.homes?.[tree.tree_id];
    if (host) {
      tree.hue ??= host.hue;
      tree.can_style_tree ??= host.can_style_tree;
    }
    for (const card of [...(tree.cards || []), ...Object.values(tree.coordinate_cards || {})]) {
      hydrateHome(card, tree.homes);
      card.links ||= [];
      card.term_use_targets ||= [];
      card.ordinary_and_term ||= [];
      card.kinds ||= {};
      card.pinned_by ||= [];
    }
    if (!tree.coordinates?.length) return tree;
    const role = tree.role ?? tree.kind ?? tree.tree_role;
    const connection = role === 'connection';
    const summaries = connection ? null : new Map([...Object.values(tree.coordinate_cards || {}), ...(tree.cards || [])]
      .map((card) => [card.address, card.ordinary_and_term?.length ? { ...card, kinds: ordinaryKinds(card) } : card]));
    normalizeCoordinateTree(tree, summaries);
    const outline = ZtLayout.coordinateOutline(tree.coordinates, summaries, tree.connections);
    for (const node of outline.card.values()) {
      if (!node.station) continue;
      const row = node.coordinate;
      const live = row.status === 'live';
      const homeTreeKey = row.edge === 'root' ? tree.tree : (live && row.home_tree_key) || CONN.treeOf(row.home_address);
      const homeTreeId = live ? row.home_tree_id ?? null : null;
      const role = row.home_role ?? CONN.roleOf(homeTreeKey);
      const styleIds = (cardStyleIds(row) || []).filter((id) => typeof id === 'string');
      const treeStyleId = row.tree_style_id ?? null;
      Object.assign(node.station, {
        tree: homeTreeKey, role, hue: (live ? row.home_hue : null) ?? CONN.treeHue(homeTreeId || homeTreeKey, role),
        foreign: live && (homeTreeId && tree.tree_id ? homeTreeId !== tree.tree_id : Boolean(homeTreeKey && homeTreeKey !== tree.tree)),
        styleIds, styles: styleIds.map((id) => tree.styles?.[id]).filter(Boolean),
        treeStyle: tree.styles?.[treeStyleId] ?? null, treeStyleId, homeTreeId, homeTreeKey,
        canStyleCard: row.can_style_card, canStyleTree: row.can_style_tree,
      });
      if (row.edge === 'root') {
        node.kind = 'connection';
        if (tree.untitled || row.title === tree.tree) node.title = '';
      }
    }
    const mapCards = [...outline.card.values()];
    return { ...tree, kind: tree.kind ?? tree.role ?? tree.tree_role, root: outline.byCoordId.get(outline.root)?.coord ?? tree.root,
      cards: connection ? mapCards : tree.cards, mapCards, outline, byId: outline.byCoordId,
      byCoord: outline.byCoord, byHome: outline.byHome, coordinatesByCard: outline.coordinatesByCard };
  }

  async function connApi(tool, args, signal, current) {
    return api('connection', { tool, args: args || {} }, signal, current);
  }

  function stationAction(station) {
    const navigation = state.navigation;
    return () => {
      const subject = actionSubject();
      return subject.kind !== 'pending' && state.navigation === navigation
        && coordId(subject.station) === coordId(station);
    };
  }

  /** Run a write: a plan is shown first and confirmed with its word, then the write commits. */
  async function connWrite(title, tool, args, current = () => true) {
    if (!current()) return null;
    let answer = await connApi(tool, args, undefined, current);
    if (!answer || !current()) return null;
    if (answer.applied === false) {
      const review = CONN.glossReview(answer);
      let extra = {};
      if (review.length) {
        const updates = {};
        for (const item of review) {
          const kept = await promptValue(`Review the gloss of ${item.coord}`,
            'Its predecessor changes. Keep the text (as reviewed), change it, or clear the field to drop it:', item.gloss);
          if (kept === null || !current()) return null;
          const checked = CONN.checkGloss(kept);
          if (!checked.ok) throw new Error(checked.error);
          updates[item.placement_id] = checked.gloss;
        }
        extra = { gloss_updates: { ...(args.gloss_updates || {}), ...updates } };
        // The decisions are part of the request: plan again with them (a preview never writes),
        // then confirm that plan; a write that needs no confirmation any more is sent as it is.
        const reviewed = answer.expected_revision;
        answer = await connApi(tool, { ...args, ...extra, preview: true }, undefined, current);
        if (!answer || !current()) return null;
        // The decisions answer the glosses shown: a plan made at another revision was not reviewed.
        if (answer.expected_revision !== reviewed) throw new Error('The archive changed during the gloss review; nothing was written. Run the action again.');
        // Once a review started, nothing applies without confirmation: a plan that no longer asks
        // for it changed under the review.
        if (!answer.confirm) throw new Error('The plan changed during the gloss review; nothing was written. Run the action again.');
      }
      const ok = await confirmPlan(title, answer.lines || [], answer.confirm);
      if (!ok || !current()) return null;
      const confirmed = { ...args, ...extra, confirm: answer.confirm, expected_revision: answer.expected_revision };
      confirmed['plan_hash'] = answer.plan_hash;
      answer = await connApi(tool, confirmed, undefined, current);
    }
    return current() ? answer : null;
  }

  /** Leave a station to read its Card at home: one action brings the reader back to this station. */
  function excursion(s) {
    const host = state.conn?.tree?.tree;
    state.excursion = { id: s.placement_id, label: host ? `${s.coord} in ${host}` : s.coord };
    go(s.home_address);
  }

  function openConnTree(handle) {
    if (handle.includes('#') && CONN.roleOf(handle) === 'connection') return go(handle);
    const hash = CONN.treeHash(handle);
    if (location.hash === hash) route();
    else location.hash = hash;
  }

  function openStation(id) {
    const hash = CONN.stationHash(id);
    if (location.hash === hash) route();
    else location.hash = hash;
  }

  const coordinateRead = () => PORTABLE ? 'list_placements' : 'list_coordinates';
  // Older Portable projections omit some stamps. They all read the same immutable package.
  const sameRevision = (value, revision) => value.archive_revision === revision
    || (PORTABLE && (value.archive_revision == null || revision == null));
  const contentRevisionOf = (value) => value?.content_revision ?? value?.archive_revision;
  const overviewContentRevision = (overview) => overview?.content_revision ?? overview?.revision;
  const sameContentRevision = (value, revision) => contentRevisionOf(value) === revision
    || (PORTABLE && (contentRevisionOf(value) == null || revision == null));

  // Resolve and Places can still carry only a transaction stamp. Match it against a known
  // transaction before using it with a Card or Tree from the same content revision.
  function sameReadRevision(value, reference) {
    if (value.content_revision != null && reference.content_revision != null) {
      return sameContentRevision(value, contentRevisionOf(reference));
    }
    return sameRevision(value, reference.archive_revision)
      || (reference.content_revision != null && sameRevision(value, state.revision)
        && sameContentRevision(reference, cardRevision()));
  }

  function requireCoherent(condition) {
    if (!condition) throw Object.assign(new Error('The archive changed while the reader was loading. Try again.'), { code: 'archive_moved' });
  }

  function cardHostMatches(card, tree, place) {
    if (archiveResetMoved(card) || archiveResetMoved(tree)
      || (card.reset_gen != null && tree.reset_gen != null && card.reset_gen !== tree.reset_gen)) return false;
    if (place?.tree_id != null && place.tree_id !== tree.tree_id) return false;
    if (place?.host_tree_rev != null && tree.tree_rev != null) return place.host_tree_rev === tree.tree_rev;
    return sameReadRevision(tree, card);
  }

  function stationMatches(card, station, tree) {
    if (!station) return false;
    if (!card) return station.status !== 'live';
    const place = PORTABLE ? null : card.places?.find((row) => coordId(row) === coordId(station));
    return (card.card_id === station.card_id || (PORTABLE && card.card_id == null))
      && card.address === station.home_address && (tree.tree_rev == null || !Array.isArray(card.places) || !!place)
      && cardHostMatches(card, tree, place);
  }

  async function readStationCard(station, tree, signal, options) {
    if (station.status !== 'live') return null;
    try {
      const card = await readCardWithPlaces(station.home_address, undefined, contentRevisionOf(tree), signal, options);
      requireCoherent(card.card_id === station.card_id || (PORTABLE && card.card_id == null));
      return card;
    } catch (error) {
      requireCoherent(!missingCardRead(error));
      throw error;
    }
  }

  async function readLegacyConnectionTree(id, signal, generation) {
    const first = await connApi('get_connection_tree', { tree: id, limit: 5000 }, signal);
    return completeConnectionTree(id, first, signal, generation);
  }

  async function completeConnectionTree(id, first, signal, generation) {
    requireCoherent(generation === archiveReadGeneration && !signal?.aborted);
    const rows = [...coordinateRows(first)];
    const styles = { ...first.styles };
    for (let cursor = first.next_cursor; cursor; ) {
      let page;
      try {
        page = await connApi('get_connection_tree', { tree: id, limit: 5000, cursor, include_connections: false }, signal);
      } catch (error) {
        if (/stale cursor/i.test(error.message)) {
          error.code = 'archive_moved';
          if (!PORTABLE && first.tree_rev == null && first.content_revision == null) error.refreshCatalog = true;
        }
        throw error;
      }
      requireCoherent(generation === archiveReadGeneration && !signal?.aborted
        && sameRevision(page, first.archive_revision) && page.tree_id === first.tree_id);
      rows.push(...coordinateRows(page));
      Object.assign(styles, page.styles);
      cursor = page.next_cursor;
    }
    return { ...first, styles, coordinates: rows, next_cursor: null };
  }

  function stationSelection(prepared, station, card) {
    const tree = prepared.preparedTree;
    const stationId = coordId(station);
    const places = Array.isArray(card?.places)
      ? { coordinates: card.places, archive_revision: card.archive_revision, content_revision: card.content_revision, styles: card.styles } : null;
    if (prepared.role === 'connection') {
      const conn = { tree: prepared.rawTree, map: tree, byCoordId: prepared.byCoordId,
        focusCard: CONN.focusCard(tree, station.coord), stationId, station, places, companion: null, lens: null };
      return { tree, prepared, station, conn, card, workspace: tree.workspace, hash: CONN.stationHash(stationId) };
    }
    return { tree, prepared, station, card, pointer: card?.address ?? station.coord, activeCoordId: stationId,
      homeExtras: places ? { address: card.address, places } : null, workspace: tree.workspace };
  }

  /** Stage the host and Card named by a Coordinate route. Missing stations have no Card to read. */
  async function readStation(parsed, treeRead, signal, revision, options) {
    const generation = archiveReadGeneration;
    const navigation = state.navigation;
    let prepared, station, card;
    if (parsed.kind === 'conn') {
      prepared = await treeRead(CONN.treeOf(parsed.value), revision);
      const id = parsed.value.includes('/') ? prepared.byCoord.get(parsed.value) : prepared.rootCoordId;
      station = prepared.byCoordId.get(id);
      if (!station) throw new Error(`no station at ${parsed.value}`);
    } else {
      const id = parsed.value;
      if (!options.fresh) {
        const holdsStation = (entry) => treeIsCurrent(entry, revision) && entry.byCoordId.has(id);
        prepared = holdsStation(state.prepared) ? state.prepared : [...preparedTrees.values()].find(holdsStation);
      }
      if (prepared) {
        if (cachedTree(prepared.treeId, revision)) lruGet(preparedTrees, prepared.treeId);
        station = prepared.byCoordId.get(id);
      }
      else {
        const resolved = await resolveTarget('place:' + id, signal);
        requireCoherent(generation === archiveReadGeneration && !signal?.aborted);
        if (!resolved?.exists) throw new Error('Coordinate removed: this location no longer exists');
        if (navigation?.pending && state.navigation === navigation && location.hash === navigation.hash) {
          navigation.pendingHost = { treeId: resolved.host_tree_id, tree: resolved.host_tree ?? resolved.tree };
          markPendingTab();
        }
        if (PORTABLE && !resolved.host_tree) {
          prepared = await treeRead(resolved.tree ?? state.overview?.trees[0]?.tree, revision);
          station = prepared.byCoordId.get(id);
          requireCoherent(!!station && resolved.coord_id === id);
        } else if (resolved.legacy) {
          // Legacy station reads share an archive revision. If a cursor expires, retry Resolve,
          // the whole Tree, and the Card together before showing any part of the location.
          try {
            const stamp = resolved.archive_revision;
            const target = { status: resolved.status, home_address: resolved.address, card_id: resolved.card_id };
            [prepared, card] = await Promise.all([
              treeRead(resolved.host_tree, stamp),
              readStationCard(target, resolved, signal, options),
            ]);
            station = prepared.byCoordId.get(id);
            requireCoherent(station && prepared.treeUuid === resolved.host_tree_id && prepared.role === resolved.host_role
              && sameRevision(prepared.rawTree, stamp) && station.status === target.status
              && station.card_id === target.card_id && stationMatches(card, station, prepared.rawTree));
          } catch (error) {
            if (error.code === 'archive_moved') error.refreshCatalog = true;
            throw error;
          }
        } else {
          requireCoherent((resolved.status === 'missing' && resolved.address == null)
            || (resolved.status === 'live' && !!resolved.address));
          const target = { status: resolved.status, home_address: resolved.address, card_id: resolved.card_id };
          const stamp = sameRevision(resolved, state.revision)
            ? { ...resolved, content_revision: cardRevision() } : resolved;
          requireCoherent(resolved.coord_id === id);
          const hostRead = treeRead(resolved.host_tree, contentRevisionOf(stamp), { ...options, readerMap: true });
          hostRead.catch(() => {}); // The speculative host can fail before the Card arrives.
          card = resolved.address ? await readStationCard(target, stamp, signal, options) : null;
          const place = card?.places?.find((row) => coordId(row) === id);
          const host = { tree: resolved.host_tree, tree_id: resolved.host_tree_id, role: resolved.host_role,
            tree_rev: place?.host_tree_rev };
          const matches = (entry) => entry.treeUuid === host.tree_id && entry.role === host.role
            && stationMatches(card, entry.byCoordId.get(id), entry.rawTree);
          const loadMap = selectionMapRead(hostRead, treeRead, host.tree, contentRevisionOf(stamp), options, matches);
          if (card && options.deferMap && !PORTABLE) {
            return deferredSelection(card, place ?? { coord_id: id, coord: resolved.coord ?? card.address, is_filing: false }, host, loadMap,
              (entry) => stationSelection(entry, entry.byCoordId.get(id), card));
          }
          ({ entry: prepared } = await loadMap(() => generation === archiveReadGeneration && !signal?.aborted));
          requireCoherent(!!prepared);
          station = prepared.byCoordId.get(id);
        }
      }
    }
    requireCoherent(generation === archiveReadGeneration && !signal?.aborted);
    if (card === undefined) card = await readStationCard(station, prepared.rawTree, signal, options);
    requireCoherent(generation === archiveReadGeneration);
    if (!stationMatches(card, station, prepared.rawTree)) {
      const id = coordId(station);
      const place = card?.places?.find((row) => coordId(row) === id);
      const host = { tree: prepared.treeId, tree_id: prepared.treeUuid, role: prepared.role, tree_rev: place?.host_tree_rev };
      const matches = (entry) => entry.treeUuid === host.tree_id && stationMatches(card, entry.byCoordId.get(id), entry.rawTree);
      const loadMap = selectionMapRead(Promise.resolve(null), treeRead, host.tree, revision, options, matches);
      if (card && options.deferMap && !PORTABLE) {
        return deferredSelection(card, place ?? station, host, loadMap,
          (entry) => stationSelection(entry, entry.byCoordId.get(id), card));
      }
      ({ entry: prepared } = await loadMap(() => generation === archiveReadGeneration && !signal?.aborted));
      requireCoherent(!!prepared);
      station = prepared.byCoordId.get(id);
    }
    return stationSelection(prepared, station, card);
  }

  /** The Map's tree menu acts on the displayed host. It stands in the stage
   *  header and opens downward toward the side of the stage with room, so it lies over the Map (GUI-11). */
  function renderMapTreeMenu(tree) {
    const bar = $('#conn-bar');
    bar.replaceChildren(h('button', {
      class: 'mini-btn', text: 'Tree ▾', 'aria-haspopup': 'menu',
      title: `Actions for ${tree.root}`,
      onclick: (event) => {
        const box = event.currentTarget.getBoundingClientRect();
        // Open toward the side of the stage with room, so the menu never covers the rail or the reader.
        const stage = $('#stage-head').getBoundingClientRect();
        const alignRight = box.left + 300 > stage.right;
        treeMenu.open(tree, alignRight ? box.right : box.left, box.bottom + 6, 'actions', false, { here: true, alignRight });
      },
    }));
  }

  async function mountHere(parent, asSide = false) {
    const conn = state.conn;
    const current = stationAction(conn?.station);
    if (!conn || !current()) return;
    const answerText = await promptValue(asSide ? 'Mount Side branches' : 'Mount Cards', `The Cards to mount ${asSide ? 'as Side branches of' : 'after'} ${conn.station.coord}, in order: addresses, Citation keys or handles such as ~3#2, separated by spaces or commas`, '');
    if (!answerText) return;
    const targets = CONN.mountTargets(answerText);
    if (!targets.length) return;
    const side = asSide && conn.station.edge !== 'root';
    const args = { host: conn.tree.tree, parent_placement_id: parent || conn.stationId, edge: side ? 'side' : 'direct', targets };
    const answer = await connWrite(`Mount ${targets.length === 1 ? targets[0] : `${targets.length} Cards`}`, 'place_card', args, current);
    if (!answer || !current()) return;
    const placed = answer.placed || [];
    const already = answer.already_placed || [];
    toast([placed.length ? `mounted ${placed.length}: ${placed.map((p) => p.coord).join(', ')}` : null,
      already.length ? `already in the tree: ${already.map((a) => `${a.target} at ${a.coord}`).join(', ')}` : null].filter(Boolean).join(' · ') || 'nothing to mount');
    if (placed.length) openStation(placed[placed.length - 1].placement_id);
    else if (already.length === 1) openStation(already[0].placement_id);
  }

  // ------------------------------------------------ a station read like any Card
  // A Card in a Connection tree reads exactly as it reads at home: the same index card, the same
  // Links and the same row of actions. What the station adds lies in the card's own forms: each of
  // its coordinates is a stamp on the card's head (its home address, then every station, the one
  // open here inked), the curator's note is a pencil line under the title, the tree connections are
  // chips like the Links, and the station's actions stand in the action row.

  /** A Connection root whose title is its own handle: written without a title (D2). */
  const untitledRoot = (card) => !!card && CONN.roleOf(card.address) === 'connection'
    && CONN.treeOf(card.address) === card.address && (!card.title || card.title === card.address);

  /** A tree's name for a tooltip: its title when the cabinet knows it, else its id. */
  function treeName(tree) {
    if (state.conn && state.conn.tree && state.conn.tree.tree === tree) return `${state.conn.tree.title || tree} (${tree})`;
    const known = state.overviewTreesById.get(tree);
    return known ? `${known.title} (${tree})` : tree;
  }

  /**
   * Every coordinate of a Card stands on the top of every card that shows it: the reader, every
   * Map card in every tree, the Table, the previews. The rows come from what the page holds (the
   * open tree's coordinates and `elsewhere`, the reader's places) and, for a Card outside the open
   * tree, from `/api/places`, asked in batches and kept for one archive revision.
   */
  const placesCache = { revision: null, rows: new Map(), asked: new Set(), queue: new Set(), timer: null, waiting: new Set() };
  const fullPlaces = (home) => state.homeExtras?.address === home ? state.homeExtras.places
    : state.card?.address === home ? state.conn?.places : null;
  const fetchedPlaces = (home) => placesCache.revision === cardRevision() ? placesCache.rows.get(home) : null;

  /** What the page knows of one Card's coordinates; `complete` when that is all of them. */
  function knownPlaces(home) {
    const known = new Map();
    const here = state.coordinatesByCard.get(home) ?? [];
    const elsewhere = state.tree?.elsewhere || state.prepared?.rawTree?.elsewhere;
    const fullRead = fullPlaces(home);
    const fetched = fetchedPlaces(home);
    const outside = elsewhere?.[home] ?? [];
    const fullRows = coordinateRows(fullRead);
    const identifiesCard = (row) => row.status !== 'missing' && row.card_id;
    const cardId = (state.card?.address === home ? state.card.card_id : null)
      ?? here.find(identifiesCard)?.card_id ?? fullRows.find(identifiesCard)?.card_id
      ?? fetched?.find(identifiesCard)?.card_id ?? outside.find(identifiesCard)?.card_id;
    // Prepared occurrences carry station details that the lightweight places reads can omit.
    let expectedCount;
    for (const source of [fetched || [], fullRows, outside, here]) {
      for (const row of source) {
        const id = coordId(row) || row.coord;
        if (!id || row.status === 'missing' || (cardId && row.card_id && row.card_id !== cardId)) continue;
        const previous = known.get(id);
        known.set(id, previous ? { ...previous, ...row } : row);
        if (Number.isInteger(row.places)) expectedCount = row.places;
      }
    }
    const rows = [...known.values()];
    return { rows, complete: Boolean(fullRead || fetched) || (Number.isInteger(expectedCount) && rows.length === expectedCount) };
  }

  /** One Card's coordinates in stamp order: home, the place this card stands for, then the rest. */
  function placesOf(home, here = {}, appearance = null) {
    const occurrence = state.byCoordId.get(here.id) ?? state.coordinatesByCard.get(home)?.[0];
    if (occurrence?.places === 1 && occurrence.is_filing && occurrence.home_address === home && occurrence.status !== 'missing') {
      const id = coordId(occurrence);
      const current = here.id ? here.id === id : here.coord === occurrence.coord;
      if (!here.coord || current) {
        const tree = occurrence.tree || CONN.treeOf(occurrence.host || occurrence.coord);
        return { list: [{ ...occurrence, id, tree, home: true, current }], complete: true };
      }
    }
    const { rows, complete } = knownPlaces(home);
    const all = rows.map((p) => ({
      ...p, id: coordId(p), tree: p.tree || CONN.treeOf(p.host || p.coord),
      home: p.is_filing ?? (home === p.coord || (p.origin === 'native' || p.origin === 'root')),
    }));
    for (const c of all) c.current = here.id ? c.id === here.id : !!here.coord && c.coord === here.coord;
    if (home && !all.some((p) => p.home)) {
      const card = state.card?.address === home ? state.card : lookupNode(home);
      all.push({
        coord: home, tree: appearance?.homeKey ?? card?.home_tree_key ?? CONN.treeOf(home),
        tree_id: appearance?.homeTreeId ?? card?.home_tree_id,
        tree_style_id: appearance ? styleId(appearance.treeStyle) : card?.tree_style_id,
        hue: appearance?.hue ?? card?.home_hue, home: true, current: !here.id && here.coord === home,
      });
    }
    if (here.coord && !all.some((p) => p.current)) all.push({ coord: here.coord, id: here.id, tree: here.tree || CONN.treeOf(here.coord), home: false, current: true });
    const rank = (c) => (c.home ? 0 : c.current ? 1 : 2);
    return { list: all.sort((a, b) => rank(a) - rank(b) || a.coord.localeCompare(b.coord)), complete };
  }

  /** Ask `/api/places` for Cards the page cannot place yet; the answer repaints their rows. */
  function askPlaces(home) {
    const generation = archiveReadGeneration;
    if (placesCache.revision !== cardRevision()) {
      Object.assign(placesCache, { revision: cardRevision(), rows: new Map(), asked: new Set() });
      placesCache.queue.clear();
    }
    if (placesCache.asked.has(home)) return;
    placesCache.asked.add(home);
    placesCache.queue.add(home);
    if (placesCache.timer) return;
    placesCache.timer = setTimeout(() => {
      if (generation !== archiveReadGeneration) return;
      placesCache.timer = null;
      const revision = placesCache.revision;
      const stamp = { archive_revision: state.revision, content_revision: revision };
      const ats = [...placesCache.queue];
      placesCache.queue.clear();
      for (let i = 0; i < ats.length; i += 200) {
        const part = ats.slice(i, i + 200);
        const forget = () => {
          if (generation === archiveReadGeneration && revision === placesCache.revision) {
            for (const at of part) placesCache.asked.delete(at);
          }
        };
        api('places?ats=' + part.map(enc).join(',')).then((answer) => {
          if (generation !== archiveReadGeneration || revision !== cardRevision() || revision !== placesCache.revision
            || !sameReadRevision(answer, stamp)) {
            forget();
            return;
          }
          registerStyles(answer.styles, answer.archive_revision);
          for (const [at, rows] of Object.entries(answer.places || {})) {
            for (const row of rows) rememberCardAppearance(row, answer.archive_revision);
            placesCache.rows.set(at, rows.map((row) => ({ ...row, archive_revision: answer.archive_revision })));
          }
          for (const fill of [...placesCache.waiting]) fill();
        }).catch(forget);
      }
    }, 40);
  }

  /**
   * A card's top row of coordinates that fills itself: `draw(places)` makes its children from
   * `placesOf(home, here)`, and when the page cannot place the Card yet it asks the server and
   * draws again when the answer comes. A face can repaint its seal group beside the row.
   */
  function placeRow(el, home, here, draw, repaint) {
    const fill = () => {
      if (!el.isConnected && el.dataset.drawn) { placesCache.waiting.delete(fill); return; }
      const places = placesOf(home, here);
      el.replaceChildren(...draw(places).filter(Boolean));
      if (el.dataset.drawn && places.complete) repaint?.(places);
      el.dataset.drawn = '1';
      if (places.complete) placesCache.waiting.delete(fill);
      else { placesCache.waiting.add(fill); askPlaces(home); }
    };
    fill();
    return el;
  }

  /** A small card's coordinates, written small: the place it stands for faint, the others in their tree's ink. */
  function placeLabels(list, shorten = (c) => c.coord) {
    return list.map((c) => {
      const tree = coordinateTree(c);
      const el = h('span', {
        class: 'addr' + (c.current || (c.home && !list.some((p) => p.current)) ? ' here' : ' elsewhere'),
        title: `${c.coord}${c.home ? ' · home' : ''}${c.current ? ' · this place' : ''}`,
        text: shorten(c),
      });
      return applyTreeInk(el, tree, (_style, ink) => { el.style.color = ink ?? ''; });
    });
  }

  /**
   * The coordinates on the head of a card shown outside the tree it stands in (the search
   * preview, the pull-out, the study desk): every coordinate as a stamp, home first, each other
   * place with ↗ to open it there.
   */
  function placeStamps(address, repaint) {
    return placeRow(h('span', { class: 'stamps' }), address, {}, ({ list }) => list.map((c) => (c.home
      ? coordinateStamp(c)
      : h('span', { class: 'place' }, coordinateStamp(c), openTab(c)))), repaint);
  }

  /** The filing location, the open Coordinate, and every other occurrence of this Card. */
  function cardCoordinates(card) {
    const station = currentCoordinate();
    if (!card) return station ? [{ ...station, id: coordId(station), tree: station.tree || CONN.treeOf(station.host || station.coord), home: false, current: true }] : [];
    return placesOf(card.address, station ? { id: coordId(station), coord: station.coord } : { coord: card.address }).list;
  }

  /** One coordinate as the address stamp, in its tree's ink; the place being read carries a dot. */
  function coordinateStamp(c) {
    const tree = coordinateTree(c);
    const role = tree.home_role ?? CONN.roleOf(tree.tree);
    const stamp = addressStamp(c.coord);
    stamp.classList.add('coord', role);
    if (c.current) stamp.classList.add('current');
    const where = c.home ? `home, in ${treeName(c.tree)}` : `in ${treeName(c.tree)}`;
    stamp.title = `${c.coord} · ${where}${c.current ? ' · you are reading it here' : ''}${c.gloss ? `\n✎ ${c.gloss}` : ''}\nPress to copy`;
    const button = stamp.querySelector('.addr-whole');
    return applyTreeInk(stamp, tree, (style) => {
      button.setAttribute('aria-label', `Copy ${c.coord}, ${where}${c.current ? ', current location' : ''}${style?.name ? `, ${style.name}` : ''}`);
    });
  }

  /**
   * The Card head stamps every coordinate of the Card: its filing location, the place being read,
   * then every other place, each with ↗ to open it there. No other part of the reader lists them.
   */
  function coordinateHead(card) {
    const list = cardCoordinates(card);
    return h('span', { class: 'stamps', id: 'coord-stamps' }, ...list.map((c) => h('span', { class: 'place' }, coordinateStamp(c), c.current ? null : openTab(c))));
  }

  /** ↗: show the Card at this coordinate, in its tree. */
  function openTab(c) {
    return applyTreeInk(h('button', {
      class: 'open-tab', type: 'button',
      title: `Show ${c.coord} in ${treeName(c.tree)}`, 'aria-label': `Show ${c.coord} in ${treeName(c.tree)}`,
      onclick: (event) => { event.stopPropagation(); Promise.resolve().then(() => openPlace(c)).catch(fail); },
    }, '↗'), coordinateTree(c));
  }

  /** Open the exact Coordinate, with a way back when leaving a Connection station for its filing. */
  function openPlace(c) {
    // An explicit switch of tree shows the tree.
    if (state.mode !== 'map') setMode('map');
    if (c.home && state.conn?.station && c.tree !== state.conn.tree.tree) return excursion(state.conn.station);
    return c.id ? openStation(c.id) : go(c.coord);
  }

  async function addCoordinateHere(s) {
    const current = stationAction(s);
    if (!current()) return;
    const value = await promptValue('Add coordinate here', 'Card address, Citation key, or handle:', state.card?.address || '');
    if (!value?.trim() || !current()) return;
    const edge = s.edge === 'root' ? 'direct'
      : await promptValue('Choose a position', `Type "direct" to place it after ${s.coord}, or "side" for a Side branch.`, 'side');
    if (edge === null) return;
    const position = edge.trim().toLowerCase();
    if (position !== 'direct' && position !== 'side') throw new Error('Enter direct or side.');
    const answer = await connWrite('Add coordinate here', 'add_coordinate', {
      target_at: value.trim(), tree: s.tree || s.host || state.tree.tree, parent_coord_id: coordId(s), edge: position,
    }, current);
    if (answer && current()) openStation(coordId(answer));
  }

  async function detachCoordinate(s, occurrence, replacements) {
    const current = stationAction(s);
    if (!current()) return;
    const args = { coord_id: coordId(s), children: 'reattach' };
    if (occurrence?.home) {
      const value = await promptValue('Choose the new Filing Coordinate', replacements.map((p) => p.coord).join('\n'), replacements[0].coord);
      if (value === null) return;
      const replacement = replacements.find((p) => p.coord === value.trim());
      if (!replacement) throw new Error('Choose one of the listed Coordinates.');
      args.replacement_filing_coord_id = replacement.id;
    }
    const answer = await connWrite('Remove this coordinate', 'detach_coordinate', args, current);
    if (!answer || !current()) return;
    const filing = args.replacement_filing_coord_id || cardCoordinates(state.card).find((p) => p.home)?.id;
    if (filing && filing !== coordId(s)) openStation(filing);
    else if (coordParent(s)) openStation(coordParent(s));
    else go(null);
  }

  async function refileHere(s) {
    const current = stationAction(s);
    const answer = await connWrite('Refile here', 'refile_card', { card_id: s.card_id, to_coord_id: coordId(s) }, current);
    if (answer && current()) openStation(coordId(s));
  }

  function coordinateInspector(card) {
    const coords = cardCoordinates(card);
    const s = currentCoordinate();
    const current = coords.find((p) => p.current);
    const others = coords.filter((p) => !p.current);
    const filing = coords.find((p) => p.home);
    const writable = (p) => p?.can_edit_coordinate ?? p?.can_edit_placement;
    const hostWorkspace = s?.host_workspace || (state.conn?.tree || state.tree)?.workspace;
    const canEdit = !PORTABLE && writable(s);
    const replacements = others.filter((p) => p.id && writable(p) && p.host_workspace === card?.workspace);
    const editableCard = s?.can_edit_card ?? card?.writable ?? false;
    const validFiling = !!filing?.id && filing.status === 'live' && filing.is_filing === true
      && (filing.edge === 'direct' || filing.edge === 'side');
    const canRefile = canEdit && editableCard && card && current && !current.home && validFiling
      && hostWorkspace === card.workspace;
    const canDetach = canEdit && current && s.edge !== 'root' && (!current.home || replacements.length);
    // The coordinates themselves stand only on the Card head (coordinateHead); here are their actions.
    if (!canEdit) return null;
    // The place's own actions sit under a label that names the place they act on (GUI-10).
    return h('section', { class: 'coordinate-inspector' },
      h('div', { class: 'section-label', text: `This place · ${s.coord}` }),
      h('div', { class: 'actions' },
        actionButton('Add coordinate here', null, () => addCoordinateHere(s)),
        canDetach ? actionButton('Remove this coordinate', null, () => detachCoordinate(s, current, replacements)) : null,
        canRefile ? actionButton('Refile here', null, () => refileHere(s)) : null,
      ),
    );
  }

  /** The station's note: the curator's pencil line under the title, as the Map shows it. */
  function stationNote() {
    const s = state.conn && state.conn.station;
    if (!s) return null;
    const editable = canEditCoordinate(s) && s.edge !== 'root';
    if (!s.gloss && !editable) return null;
    return h(editable ? 'button' : 'p', {
      class: 'station-note' + (editable ? ' editable' : '') + (s.gloss ? '' : ' empty'), type: editable ? 'button' : null,
      title: editable ? 'Why this Card stands here · press to write or change the note' : 'Why this Card stands here',
      onclick: editable ? () => { if (stationAction(s)()) editGloss(s).catch(fail); } : null,
    }, s.gloss || 'Add a note: why this Card stands here');
  }

  /** The station's tree connections, read like the Card's Links: one chip each, the far end's
   *  coordinate and title, the relation word before it. */
  function connectionChips() {
    const conn = state.conn;
    const s = conn && conn.station;
    if (!s) return null;
    const id = coordId(s);
    const lists = CONN.panel(state.outline?.incidentEdges?.get(id) ?? [], id);
    const all = [...lists.outgoing.map((e) => ['out', e]), ...lists.incoming.map((e) => ['in', e]), ...lists.neutral.map((e) => ['both', e])];
    if (!all.length) return null;
    const editable = canEditCoordinate(s);
    const chipOf = ([way, e]) => {
      const end = coordId(e.from) === id ? e.to : e.from;
      const endId = coordId(end);
      const p = state.byCoordId.get(endId) || {};
      const tree = p.edge === 'root' ? conn.tree : {
        tree: p.home_tree_key ?? CONN.treeOf(p.home_address || conn.tree.tree), tree_id: p.home_tree_id,
        home_role: p.home_role, hue: p.home_hue, tree_style_id: p.tree_style_id,
        archive_revision: conn.tree.archive_revision, missing: p.status === 'missing',
      };
      const address = h('span', { class: 'addr' }, p.coord || '');
      const word = e.relation_label || e.relation_kind;
      return applyTreeInk(h('span', { class: 'conn-chip ' + way, style: `--coord-h:${CONN.OWN_HUE}` },
        h('button', {
          class: 'chip', type: 'button',
          title: CONN.sentence(e) + (e.note ? `\n\n${e.note}` : '') + '\n\nA connection recorded in this tree, not a Link in either Card',
          onclick: () => openStation(endId),
        },
          h('span', { class: 'way', text: way === 'out' ? '→' : way === 'in' ? '←' : '↔' }),
          word ? h('span', { class: 'rel', text: word }) : null,
          address,
          h('span', { class: 't', text: end.title || p.title || p.home_address || '' })),
        editable ? h('span', { class: 'conn-tools' },
          h('button', { type: 'button', title: 'Change the label or the note', text: '✎', onclick: () => { if (stationAction(s)()) editConnection(e).catch(fail); } }),
          h('button', { type: 'button', class: 'danger', title: 'Remove this connection', text: '×', onclick: () => {
            const current = stationAction(s);
            if (!current()) return;
            connWrite('Delete connection', 'delete_connection', { connection_id: e.connection_id }, current)
              .then((done) => { if (done && current()) openStation(s.placement_id); }).catch(fail);
          } })) : null), tree, (style) => {
        address.querySelector('.zt-seal')?.remove();
        const seal = styleSeal(style);
        if (seal) address.prepend(seal);
      });
    };
    return [h('div', { class: 'section-label', text: `Connections in ${conn.tree.tree} · ${all.length}` }), h('div', { class: 'chips conn-chips' }, all.map(chipOf))];
  }

  /** The station's row of actions, in the place and the form of a Card's. */
  /** The actions of the station: those of the Connection tree it stands in. The Card's own actions
   *  come first in the same row, as they do at home. */
  function stationTreeActions() {
    const subject = actionSubject();
    const s = subject.station;
    if (!subject.connection) return [];
    const editHost = canEditCoordinate(s);
    const root = s.edge === 'root';
    const live = s.status === 'live';
    const readOnly = state.unmappedStation ? 'The Map is unavailable for this coordinate' : 'This tree is read-only here';
    const off = (title) => ({ disabled: true, title });
    const more = [
      ['Move this station', () => moveStation(s), false, editHost && !root ? null : root ? 'The root stays' : readOnly],
      s.status === 'missing' ? ['Rebind to another Card', () => rebindStation(s), false, editHost ? null : readOnly] : null,
      s.origin === 'native' && !root && live ? ['Promote to a Topic home', () => promoteNative(s), false, editHost ? null : readOnly] : null,
      ['Copy station bookmark', async () => { if (await copyText(`place:${s.placement_id}`)) toast('station bookmark copied'); }],
    ].filter(Boolean);
    return [
      actionButton('Connect', null, () => connectDialog(), editHost ? { title: 'Record a connection from this station to another station of the tree' } : off(readOnly)),
      actionButton('Mount', 'n', () => runCommand('n'), editHost ? { title: 'Mount a Card after this station' } : off(readOnly)),
      actionButton('Side', 'b', () => runCommand('b'), editHost && !root ? { title: 'Mount a Card as a Side branch of this station' } : off(root ? 'The root takes no Side branch' : readOnly)),
      moreButton(more, 'Station ▾'),
    ];
  }

  /** More ▾: the occasional actions, in a small menu beside the frequent ones; the same menu at home
   *  and at a station. An entry is [label, run, danger, why-not]: with a reason it stays, greyed. */
  let closeMore = null;
  function moreButton(entries, label = 'More ▾') {
    const items = () => (typeof entries === 'function' ? entries() : entries).filter(Boolean);
    const button = h('button', { class: 'btn more-btn', type: 'button', 'aria-haspopup': 'menu', title: 'The occasional actions: ' + items().map((e) => e[0]).join(', '), text: label });
    button.addEventListener('click', (event) => {
      event.stopPropagation();
      if (actionSubject().kind === 'pending') return;
      if (closeMore) closeMore();
      const close = () => { menu.remove(); document.removeEventListener('pointerdown', outside, true); window.removeEventListener('hashchange', close); closeMore = null; };
      const menu = h('div', { class: 'more-menu', role: 'menu', 'aria-label': `${label.replace(' ▾', '')} actions` },
        ...items().map(([label, run, danger, why, hint]) => h('button', {
          class: 'pm-item' + (danger ? ' danger' : ''), type: 'button', role: 'menuitem', disabled: why ? true : null, title: why || hint || null,
          onclick: () => { close(); if (actionSubject().kind !== 'pending') Promise.resolve().then(run).catch(fail); },
        }, h('span', { class: 'pm-label', text: label }))));
      const outside = (e) => { if (!menu.contains(e.target) && e.target !== button) close(); };
      menu.addEventListener('keydown', (e) => {
        e.stopPropagation();
        const items = [...menu.querySelectorAll('.pm-item:not([disabled])')];
        const at = items.indexOf(document.activeElement);
        if (e.key === 'Escape') { e.preventDefault(); close(); button.focus(); }
        else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); const next = items[(at + (e.key === 'ArrowDown' ? 1 : items.length - 1)) % items.length]; if (next) next.focus(); }
      });
      const box = button.getBoundingClientRect();
      menu.tabIndex = -1;
      menu.style.left = `${Math.round(Math.min(box.left, window.innerWidth - 260))}px`;
      menu.style.top = `${Math.round(box.bottom + 6)}px`;
      document.body.append(menu);
      // Above the button when it would run past the bottom of the window.
      if (box.bottom + 6 + menu.offsetHeight > window.innerHeight - 8) menu.style.top = `${Math.round(Math.max(8, box.top - 6 - menu.offsetHeight))}px`;
      document.addEventListener('pointerdown', outside, true);
      window.addEventListener('hashchange', close);
      closeMore = close;
      const first = menu.querySelector('.pm-item:not([disabled])');
      (first || menu).focus();
    });
    return button;
  }

  /** A Missing Coordinate keeps its place, gloss and successors after its Card is deleted. */
  function missingStationCard(s = state.conn?.station) {
    if (!s) return [h('div', { class: 'welcome' }, h('p', { text: 'This station no longer exists.' }))];
    const conn = state.conn;
    const previous = s.home_address || s.last_address;
    const children = conn ? [] : [...state.byCoordId.values()].filter((p) => coordParent(p) === coordId(s));
    const canRepair = !PORTABLE && s.edge !== 'root' && (s.can_edit_coordinate ?? s.can_edit_placement);
    return [h('article', { class: 'card missing-station' },
      h('header', { class: 'card-head' },
        h('div', { class: 'card-meta' }, h('span', { class: 'kind-tag', text: conn ? 'Missing mount' : 'Missing Coordinate' }), coordinateHead(null)),
        h('h1', { class: 'title' }, s.title || s.last_title || previous || s.coord),
      conn ? stationNote() : s.gloss ? h('p', { class: 'station-note', text: s.gloss }) : null,
      actionButton('Style Card', null, null, { disabled: true, title: 'This mount has no live Card' })),
      h('div', { class: 'md' }, h('p', { class: 'empty', text: `Its Card ${previous} was deleted at home.` }))),
    conn
      ? h('div', { class: 'card-tools' }, connectionChips(), h('div', { class: 'actions' }, ...stationTreeActions()))
      : h('div', { class: 'card-tools' },
        children.length ? h('section', {},
          h('div', { class: 'section-label', text: 'Child Coordinates' }),
          h('ul', { class: 'coordinate-list' }, children.map((p) => h('li', {},
            h('a', { class: 'chip', href: CONN.stationHash(coordId(p)), title: p.gloss || p.title },
              h('span', { class: 'addr', text: p.coord }), h('span', { class: 't', text: p.title || p.last_title || '' })),
          ))),
        ) : null,
        canRepair ? h('div', { class: 'actions' },
          actionButton('Rebind', null, () => rebindStation(s)),
          actionButton('Detach', null, () => detachCoordinate(s)),
        ) : null,
      )];
  }

  /** Connect this station to another one: the far station, the direction, a word, a kind, a note. */
  function connectDialog() {
    const conn = state.conn;
    const s = conn?.station;
    const current = stationAction(s);
    if (!s || !current()) return;
    const others = (conn.tree.placements || []).filter((p) => p.placement_id !== s.placement_id);
    if (!others.length) throw new Error('This tree has no other station to connect to');
    return new Promise((resolve) => {
      const labels = CONN.labelSuggestions(conn.tree.connections);
      const to = h('select', { 'aria-label': 'Other station' }, others.map((p) => h('option', { value: p.placement_id, text: `${p.coord} · ${p.title || p.home_address}` })));
      const direction = h('select', { 'aria-label': 'Direction' }, h('option', { value: 'neutral', text: 'between the two (no direction)' }), h('option', { value: 'directed', text: `from ${s.coord} to the other` }));
      const label = h('input', { placeholder: 'a word or two, in your words', list: 'conn-labels', maxlength: '64', autocomplete: 'off' });
      const kind = h('select', { 'aria-label': 'Kind' }, h('option', { value: '', text: 'no kind' }), CONN.KINDS.map((k) => h('option', { value: k, text: k })));
      const note = h('input', { placeholder: 'a note (optional, plain text)', maxlength: '800', autocomplete: 'off' });
      const msg = h('span', { class: 'msg' });
      const ok = h('button', { class: 'btn primary', text: 'Connect' });
      const cancel = h('button', { class: 'btn', text: 'Cancel' });
      const row = (text, field) => h('label', { class: 'conn-field' }, h('span', { text }), field);
      const close = openOverlay(h('div', { class: 'sheet-dlg narrow', role: 'dialog' },
        h('div', { class: 'dlg-head' }, h('h3', { text: `Connect ${s.coord}` })),
        h('div', { class: 'confirm-body conn-form' },
          row('To', to), row('Direction', direction), row('Label', label), h('datalist', { id: 'conn-labels' }, labels.map((l) => h('option', { value: l }))),
          row('Kind', kind), row('Note', note)),
        h('div', { class: 'dlg-foot' }, msg, cancel, ok)));
      cancel.addEventListener('click', () => { close(); resolve(null); });
      ok.addEventListener('click', async () => {
        if (!current()) { close(); resolve(null); return; }
        const input = {
          tree: conn.tree.tree, from_placement_id: s.placement_id, to_placement_id: to.value, direction: direction.value,
          relation_label: label.value.trim() || undefined, relation_kind: kind.value || undefined, note: note.value.trim() || undefined,
        };
        const checked = CONN.checkConnection(input);
        if (!checked.ok) { msg.textContent = checked.error; return; }
        try {
          const answer = await connApi('connect_placements', input, undefined, current);
          close();
          if (!answer || !current()) { resolve(answer); return; }
          toast(answer.already_connected ? 'these two stations are already connected' : `connected: ${answer.sentence}`);
          openStation(s.placement_id);
          resolve(answer);
        } catch (error) { msg.textContent = String(error.message || error); }
      });
      to.focus();
    });
  }

  async function editGloss(s) {
    const current = stationAction(s);
    if (!current()) return;
    const value = await promptValue(`Gloss of ${s.coord}`, `Why this Card sits here (one line, at most ${CONN.GLOSS_LIMIT} characters, no Links). Clear it to remove the gloss:`, s.gloss || '');
    if (value === null || !current()) return;
    const checked = CONN.checkGloss(value);
    if (!checked.ok) throw new Error(checked.error);
    await connApi('edit_placement', { placement_id: s.placement_id, gloss: checked.gloss, base_gloss: s.gloss ?? null }, undefined, current);
    if (current()) openStation(s.placement_id);
  }

  async function editConnection(edge) {
    const s = state.conn?.station;
    const current = stationAction(s);
    if (!s || !current()) return;
    const label = await promptValue('Label', 'A free label in your words (1–32 characters); clear it to remove:', edge.relation_label || '');
    if (label === null || !current()) return;
    const note = await promptValue('Note', 'A plain-text note (at most 400 characters); clear it to remove:', edge.note || '');
    if (note === null || !current()) return;
    const args = { connection_id: edge.connection_id, relation_label: label.trim() || null, note: note.trim() || null, base_updated_at_rev: edge.updated_at_rev };
    const checked = CONN.checkConnection({ relation_label: label, note, relation_kind: edge.relation_kind, direction: edge.direction });
    if (!checked.ok) throw new Error(checked.error);
    await connApi('edit_connection', args, undefined, current);
    if (current()) openStation(coordId(s));
  }

  /** Develop an assertion: a native synthesis Card citing both endpoints, as a Side branch. */
  async function developAssertion(edge) {
    const conn = state.conn;
    const current = stationAction(conn?.station);
    if (!conn || !current()) return;
    const title = await promptValue('Develop an assertion', 'Title of the new native Card that states and argues this connection:', CONN.sentence(edge));
    if (!title || !current()) return;
    const cite = (end) => {
      const p = (conn.tree.placements || []).find((x) => x.placement_id === end.placement_id);
      return p && p.citation ? p.citation : `[[${p ? p.home_address : end.title}]]`;
    };
    const body = `${cite(edge.from)} ${edge.relation_label || edge.relation_kind || '与'} ${cite(edge.to)}。${edge.note ? '\n\n' + edge.note : ''}`;
    const parent = conn.station.edge === 'root' ? null : conn.stationId;
    const answer = await connApi('create_connection_card', { tree: conn.tree.tree, parent_placement_id: parent || conn.tree.root_placement_id, edge: parent ? 'side' : 'direct', title, body }, undefined, current);
    if (!answer || !current()) return;
    toast(`wrote ${answer.handle}; the connection stays until you remove it`);
    openStation(answer.placement_id);
  }

  async function moveStation(s) {
    const current = stationAction(s);
    if (!current()) return;
    const where = await promptValue(`Move ${s.coord}`, 'The new parent station (a coordinate such as ~7/1), then optionally "side":', '');
    if (!where) return;
    const [parent, edge] = where.trim().split(/\s+/);
    const answer = await connWrite(`Move ${s.coord}`, 'move_placement', { placement_id: s.placement_id, destination: { parent, edge: edge === 'side' ? 'side' : 'direct' } }, current);
    if (answer && current()) openStation(s.placement_id);
  }

  async function unplaceStation(s) {
    const current = stationAction(s);
    const tree = state.conn?.tree;
    if (!tree || !current()) return;
    const hasChildren = coordinateRows(tree).some((p) => coordParent(p) === coordId(s));
    const args = { coord_id: coordId(s) };
    if (hasChildren) {
      const policy = await promptValue(`Unplace ${s.coord}`, 'It has successors: type "reattach" (they take its place) or "detach" (the whole branch goes):', 'reattach');
      if (!policy) return;
      args.children = policy.trim();
    }
    const answer = await connWrite(`Unplace ${s.coord}`, 'detach_coordinate', args, current);
    if (answer && current()) openStation(coordParent(s) || tree.root_coord_id || tree.root_placement_id);
  }

  async function rebindStation(s) {
    const current = stationAction(s);
    if (!current()) return;
    const tree = state.conn?.tree || state.tree;
    const target = await promptValue(`Rebind ${s.coord}`, 'The live Card that should stand here instead:', '');
    if (!target?.trim() || !current()) return;
    const id = coordId(s);
    const incident = (tree.connections || []).filter((c) => coordId(c.from) === id || coordId(c.to) === id);
    const dispositions = {};
    for (const c of incident) {
      const keep = await confirmPlan('Connection of the missing Card', [CONN.sentence(c), 'Type `keep` to recreate it on the new Card; cancel to delete it.'], 'keep');
      if (!current()) return;
      dispositions[c.connection_id] = keep ? 'keep' : 'delete';
    }
    const answer = await connWrite(`Rebind ${s.coord}`, 'rebind_coordinate', { coord_id: id, target_at: target.trim(), connection_dispositions: dispositions }, current);
    if (answer && current()) openStation(coordId(answer));
  }

  async function promoteNative(s) {
    const current = stationAction(s);
    if (!current()) return;
    const to = await promptValue(`Promote ${s.home_address}`, 'A free Location in a Topic tree of the same Workspace (for example 3/6). Its handle keeps citing it:', '');
    if (!to) return;
    const answer = await connWrite(`Promote ${s.home_address}`, 'promote_card', { at: s.home_address, to: to.trim() }, current);
    if (answer && current()) { toast(`${answer.handle} now lives at ${answer.address}`); openStation(s.placement_id); }
  }

  /** The companion pane: another Card beside the anchored one, without moving the Pointer. */
  async function companion(end, mark) {
    const current = readerRequest(carrierLoads);
    const p = (state.conn.tree.placements || []).find((x) => x.placement_id === end.placement_id);
    const address = p ? p.home_address : end.address;
    if (!address || (p && p.status === 'missing')) throw new Error('that end is a Missing mount');
    const card = await api('card?at=' + enc(address));
    if (!current()) return;
    state.conn.companion = { card, mark };
    paintReader();
  }

  function companionPane(entry) {
    const { card, mark } = entry;
    let body;
    if (mark) {
      const [before, hit, after] = CONN.markByBytes(card.body, mark);
      body = h('pre', { class: 'companion-body' }, before, h('mark', { text: hit }), after);
    } else {
      const ctx = readOnlyMarkdown(card);
      body = h('div', { class: 'md' }, bodyNodes(card.html, ctx));
      wireMarkdown(body, ctx);
    }
    return h('aside', { class: 'companion', 'aria-label': 'Companion card' },
      h('header', {},
        h('b', { text: `${card.address} · ${card.title}` }),
        h('button', { class: 'link-btn', text: 'Open', onclick: () => go(card.address) }),
        h('button', { class: 'link-btn', text: 'Close', onclick: () => {
          carrierLoads.begin();
          if (state.conn) state.conn.companion = null; else state.companionHome = null;
          paintReader();
        } })),
      body);
  }

  /** The Dependency Lens of one Card, anchored beside it, with exact carrier sentences. */
  async function dependencyLens(address) {
    const card = actionSubject().card;
    if (card?.address !== address) return;
    const current = readerRequest(lensLoads);
    const scope = card.model || card.type === 'model' ? 'unit' : 'card';
    const args = { at: address, scope, depth: 1 };
    if (state.conn) args.overlay_tree = state.conn.tree.tree;
    const lens = await connApi('get_dependencies', args);
    if (!current() || !sameReadRevision(lens, card)) return;
    if (state.conn) state.conn.lens = lens;
    else state.lensHome = lens;
    paintReader();
  }

  function lensPane(lens) {
    const evidence = (ev) => h('li', { class: 'evidence' },
      h('span', { class: 'prov', text: ev.provenance }),
      h('button', { class: 'link-btn', text: ev.sentence, title: 'Open the carrier beside this Card with the invoking Link marked', onclick: () => companionCarrier(ev).catch(fail) }));
    const prereqs = (lens.edges || []).filter((e) => e.from === lens.focus.address);
    const overlay = lens.overlay ? (lens.overlay.connections || []) : [];
    return h('section', { class: 'lens-pane' },
      h('header', {}, h('h3', { text: `Dependency Lens · ${lens.focus.address} · ${lens.scope}` }),
        h('button', { class: 'link-btn', text: 'Seed a Connection tree', onclick: () => seedFromLens(lens).catch(fail) }),
        h('button', { class: 'link-btn', text: 'Close', onclick: () => {
          lensLoads.begin();
          carrierLoads.begin();
          if (state.conn) state.conn.lens = null; else state.lensHome = null;
          paintReader();
        } })),
      h('h4', { text: `Depends on · ${prereqs.length}` }),
      h('ul', {}, prereqs.map((e) => h('li', {}, h('button', { class: 'link-btn', text: e.to, onclick: () => go(e.to) }), h('ul', {}, e.evidence.map(evidence))))),
      h('h4', { text: `Used by · ${(lens.dependents || []).length}` }),
      h('ul', {}, (lens.dependents || []).map((d) => h('li', {}, h('button', { class: 'link-btn', text: `${d.node.address} · ${d.node.title}`, onclick: () => go(d.node.address) }), h('ul', {}, d.evidence.map(evidence))))),
      (lens.cycles || []).length ? h('p', { class: 'warn', text: `Cycles: ${lens.cycles.map((c) => c.nodes.join(' → ')).join('; ')}` }) : null,
      (lens.reach_in || []).length ? h('p', { class: 'warn', text: `Reach-in: ${lens.reach_in.map((r) => `${r.carrier} → ${r.target}`).join('; ')}` }) : null,
      overlay.length ? h('div', { class: 'lens-overlay' }, h('h4', { text: `Working connections in ${lens.overlay.tree}` }),
        h('ul', {}, overlay.map((o) => h('li', { class: 'ov ' + o.class }, h('span', { class: 'prov', text: o.class === 'both' ? 'In the Card and in this tree' : o.connection.provenance }), h('span', { text: o.connection.sentence }))))) : null,
      h('p', { class: 'hint', text: 'Only authored Card-body Links enter the dependency closure and the seed order.' }));
  }

  async function companionCarrier(ev) {
    const stillHere = readerRequest(carrierLoads);
    const card = await api('card?at=' + enc(ev.carrier));
    if (!stillHere()) return;
    // The byte range belongs to the carrier as the lens read it: a carrier edited since is shown
    // unmarked, with a note, rather than marking the wrong words.
    const current = !ev.carrier_fp || card.authored_fingerprint === ev.carrier_fp;
    if (!current) toast(`${ev.carrier} changed since the Dependency Lens read it; open the lens again to mark the exact sentence`, 'warn');
    const entry = { card, mark: current ? ev.macro_byte_range : null };
    if (state.conn) state.conn.companion = entry; else state.companionHome = entry;
    paintReader();
  }

  async function seedFromLens(lens) {
    const title = await promptValue('Seed a Connection tree', 'Title of the new tree (its stations follow the prerequisite-first order once):', `Study: ${lens.focus.title}`);
    if (!title) return;
    const answer = await connWrite('Seed', 'seed_connection_tree', { from: 'dependencies', source_params: { at: lens.focus.address, scope: lens.scope, depth: lens.depth }, title, workspace: state.workspace });
    if (answer) openConnTree(answer.tree);
  }

  /** A new Connection tree, at once: its root is an ordinary Card, untitled until you write in it
   *  (docs/connection-trees-free-proposal.md D2). The dialog asks for a title (GUI-05). */
  async function newConnectionTree(parent = null) {
    if (notInPortable('Creating a Connection tree')) return;
    if (parent && !attachmentReady(parent)) return;
    // One creation at a time: a second click while the first is on its way does nothing.
    if (creatingTree) return;
    const navigation = state.navigation;
    const generation = archiveReadGeneration;
    const workspace = state.workspace;
    const answer = await newTreeDialog(parent, workspace, (fields) => {
      if (generation !== archiveReadGeneration) throw new Error('The archive changed. Reopen the creation dialog.');
      if (creatingTree) throw new Error('Another tree is being created.');
      creatingTree = connApi('create_connection_tree', {
        workspace, ...(parent && { attached_to: parent.id }),
        ...(fields.title && { title: fields.title }), ...(fields.purpose && { purpose: fields.purpose }),
      }).finally(() => { creatingTree = null; });
      return creatingTree;
    });
    if (!answer) return;
    await refresh();
    toast(`${answer.tree} is ready: mount Cards with Mount (n), or write in its root with Edit (e)`);
    if (!parent || state.navigation === navigation) openConnTree(answer.tree);
  }
  // The creation on its way, if any: one at a time.
  let creatingTree = null;

  /** Clear a Connection root's title: the root keeps its body and is titled with its own handle
   *  again, which reads as untitled (D2). An ordinary edit, checked against the text it read. */
  async function clearRootTitle(card) {
    if (notInPortable('Editing a Card')) return;
    const current = stationAction(state.conn?.station);
    if (!current()) return;
    const full = card.text != null ? card : await cardWith(card, 'text');
    if (!current()) return;
    const lines = String(full.text || '').split('\n');
    const at = lines.findIndex((line) => /^#\s/.test(line) || line === '#');
    if (at < 0) throw new Error(`${card.address} has no title line`);
    lines[at] = `# ${card.address}`;
    const ok = await confirmPlan(`Clear the title of ${card.address}`, [`title "${card.title}" → none (the root reads as untitled; its body stays)`], 'clear');
    if (!ok || !current()) return;
    const result = await api('edit', { at: card.address, text: lines.join('\n'), base: full.text }, undefined, current);
    if (!result) return;
    toast(`${card.address} is untitled`);
    await refresh();
  }

  /** A new untitled Connection tree that starts from this Card, mounted as its first station. */
  async function treeFromCard(card, parent = null) {
    if (notInPortable('Creating a Connection tree')) return;
    if (parent && !attachmentReady(parent)) return;
    await seedFromCards(`${parent ? 'New subtree' : 'New Connection tree'} from ${card.address}`, [card.address], parent);
  }

  /** A new untitled Connection tree from the Cards on the Table, top to bottom, then left to right. */
  async function treeFromTable(parent = null) {
    if (notInPortable('Creating a Connection tree')) return;
    if (parent && !attachmentReady(parent)) return;
    const cards = tableCardAddresses();
    if (!cards.length) { toast('The Table is empty: lay Cards on it first (p)'); return; }
    await seedFromCards(`${parent ? 'New subtree from Table' : 'New Connection tree from the Table'} (${cards.length} cards)`, cards, parent);
  }

  // The reading order of a Spread: top to bottom, then left to right (as `seed` reads a Spread).
  function tableCardAddresses() {
    return spreads.cards().slice().sort((a, b) => (a.y - b.y) || (a.x - b.x) || a.at.localeCompare(b.at)).map((card) => card.at);
  }

  async function seedFromCards(title, cards, parent) {
    const navigation = state.navigation;
    const current = () => !parent || (state.navigation === navigation && attachmentReady(parent));
    const answer = await connWrite(title, 'seed_connection_tree', {
      from: 'search', source_params: { cards }, workspace: state.workspace, ...(parent && { attached_to: parent.id }),
    }, current);
    if (!answer || !answer.tree) return;
    await refresh();
    if (parent) {
      if (state.navigation !== navigation) return;
      setMode('map');
    }
    openConnTree(answer.tree);
  }

  function parentTreeContext() {
    const host = state.conn?.tree ?? state.tree;
    if (!host?.tree_id) return null;
    const id = host.attached_tree_id ?? host.tree_id;
    const parent = state.overviewTreesById.get(id) ?? state.connectionTreesById.get(id);
    const key = parent?.tree ?? host.attached_to ?? host.tree;
    const role = parent?.kind ?? parent?.role ?? CONN.roleOf(key);
    return {
      id,
      key,
      role,
      root: parent?.root ?? (role === 'topic' ? key + '/0' : key),
      hostId: host.tree_id,
      host,
      isAttached: host.attached_tree_id != null,
    };
  }

  function attachedCoordinateLabel(coord, child) {
    const suffix = coord.search(/[/#]/);
    if (suffix < 0) return coord;
    const number = child.subtree_num != null ? `~${child.subtree_num}` : coord.slice(0, suffix).match(/~\d+$/)?.[0];
    return number ? number + coord.slice(suffix) : coord;
  }

  function attachmentReady(parent) {
    return !PORTABLE && parent?.key != null && parent.key !== '' && state.connListing != null
      && parentTreeContext()?.id === parent.id && !deletedTrees.has(parent.id)
      && (state.overviewTreesById.has(parent.id) || state.connectionTreesById.has(parent.id));
  }

  // Keep a local deletion out of the UI until the listing confirms it.
  const deletedTrees = new Set();
  const liveTrees = (list) => deletedTrees.size ? list.filter((tree) => !deletedTrees.has(tree.tree_id)) : list;
  const connectionTrees = () => liveTrees(state.connListing?.trees ?? []);

  function attachedSubtrees(parent, { withDeleted = false } = {}) {
    const trees = state.subtreesByParentId.get(parent?.id) ?? [];
    return withDeleted ? trees : liveTrees(trees);
  }

  function subtreeCounts() {
    if (!deletedTrees.size) return state.subtreeCountsByParentId;
    return new Map([...state.subtreesByParentId].map(([id, trees]) => [id, liveTrees(trees).length]));
  }

  function subtreeCountPill(count, short = false) {
    const words = `${count} subtree${count === 1 ? '' : 's'}`;
    return count ? h('span', { class: 'subtree-count', text: short ? `${count} sub` : words, title: words }) : null;
  }

  const connectionTitle = (tree) => tree.untitled || untitledRoot({ address: tree.tree, title: tree.title }) ? '(untitled)' : tree.title;

  function connectionTooltip(tree) {
    const parent = state.overviewTreesById.get(tree.attached_tree_id) ?? state.connectionTreesById.get(tree.attached_tree_id);
    const key = parent?.tree ?? tree.attached_to;
    const book = key != null && key !== ''
      ? ' · ' + TREE_KIND_LABEL[parent?.kind ?? parent?.role ?? CONN.roleOf(key)] + ' ' + key + (parent?.title ? ' · ' + parent.title : '') : '';
    return `${tree.tree} · ${connectionTitle(tree) || '(untitled)'}${book}${tree.locked ? ' — locked tree' : ''} · right-click for the tree menu`;
  }

  let subtreePicker;
  function closeSubtreePicker() {
    subtreePicker?.remove();
    subtreePicker = null;
  }

  /** One small sheet of choices under the control that opened it: a lead row (a new subtree), an
   *  optional heading, then one row per subtree with its handle number in the subtree's own ink. */
  function openSubtreePicker(anchor, label, choices, filter = false) {
    closeSubtreePicker();
    const box = anchor.getBoundingClientRect();
    const rows = h('div', { class: 'subtree-options' });
    const row = (choice) => {
      if (choice.heading) return h('div', { class: 'st-heading', text: choice.heading });
      const el = h('button', {
        class: 'pm-item st-row' + (choice.lead ? ' lead' : ''), type: 'button',
        onclick: () => { closeSubtreePicker(); Promise.resolve().then(choice.run).catch(fail); },
      }, choice.icon ? stIcon(choice.icon)
        : choice.tree ? h('span', { class: 'st-num', text: `~${choice.tree.subtree_num}` }) : null,
      h('span', { class: 'pm-label' + (choice.untitled ? ' untitled' : ''), text: choice.label }),
      choice.detail ? h('span', { class: 'subtree-option-detail', text: choice.detail }) : null);
      if (choice.tree) applyTreeInk(el, { ...choice.tree, kind: 'connection' });
      return el;
    };
    const fill = (query = '') => {
      const matches = choices.filter((choice) => !query ? true : !choice.heading && !choice.lead
        && `${choice.label} ${choice.detail || ''} ${choice.search || ''}`.toLowerCase().includes(query));
      rows.replaceChildren(...(matches.some((choice) => !choice.heading) ? matches.map(row)
        : [h('div', { class: 'empty-hint', text: 'No matching subtrees.' })]));
    };
    const input = filter ? h('input', {
      type: 'search', placeholder: 'Find by handle, title or purpose', 'aria-label': 'Filter subtrees',
      oninput: (event) => fill(event.target.value.trim().toLowerCase()),
    }) : null;
    const panel = h('div', { class: 'more-menu subtree-picker', popover: 'auto', role: 'dialog', 'aria-label': label }, input, rows);
    panel.addEventListener('toggle', (event) => {
      if (event.newState === 'closed' && subtreePicker === panel) closeSubtreePicker();
    });
    panel.addEventListener('keydown', (event) => {
      event.stopPropagation();
      if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return;
      const items = [...panel.querySelectorAll('.pm-item')];
      if (!items.length) return;
      event.preventDefault();
      const at = items.indexOf(document.activeElement);
      items[(at + (event.key === 'ArrowDown' ? 1 : items.length - 1 + (at < 0 ? 1 : 0))) % items.length].focus();
    });
    fill();
    document.body.append(panel);
    subtreePicker = panel;
    panel.showPopover({ source: anchor });
    const top = box.bottom + 6;
    panel.style.left = `${Math.max(8, Math.min(box.left, innerWidth - panel.offsetWidth - 8))}px`;
    panel.style.top = `${top + panel.offsetHeight <= innerHeight - 8 ? top : Math.max(8, box.top - panel.offsetHeight - 6)}px`;
    (input || rows.querySelector('button'))?.focus();
  }

  /** File into the parent tree's subtrees from a Card or from the Table. The lead
   *  row starts a new subtree and whose other rows add to a subtree the reader may write. */
  function openSubtreeMenu(anchor, parent, { subject, start, add }) {
    const writable = attachedSubtrees(parent).filter((tree) => tree.can_edit_tree);
    openSubtreePicker(anchor, `Subtrees of ${parent.key}`, [
      { label: `New subtree from ${subject}`, icon: 'plus', lead: true, run: start },
      ...(writable.length ? [{ heading: `Add ${subject} to` }] : []),
      ...writable.map((tree) => subtreeChoice(tree, () => add(tree))),
    ], writable.length > 6);
  }

  const subtreeTabLabel = (tree) => `~${tree.subtree_num} ${connectionTitle(tree)}`;
  const subtreeChoice = (tree, run) => ({
    tree, label: connectionTitle(tree), untitled: connectionTitle(tree) === '(untitled)',
    detail: [tree.workspace !== state.workspace ? tree.workspace : null, tree.locked ? 'locked' : null].filter(Boolean).join(' · '),
    search: `${tree.tree} ~${tree.subtree_num} ${tree.purpose || ''}`, run,
  });

  // The fixed glyphs of the subtree controls: constant markup, never data.
  const ST_ICON = {
    book: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5.5 5.5A1.5 1.5 0 0 1 7 4h11v13H7a1.5 1.5 0 0 0-1.5 1.5z"/><path d="M5.5 18.5A1.5 1.5 0 0 0 7 20h11v-3"/></svg>',
    lock: '<svg viewBox="0 0 24 24" aria-hidden="true"><rect x="6" y="11" width="12" height="8.5" rx="1.8"/><path d="M9 11V8.5a3 3 0 0 1 6 0V11"/></svg>',
    plus: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 6.5v11M6.5 12h11"/></svg>',
    find: '<svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="11" cy="11" r="5.5"/><path d="m15.2 15.2 3.8 3.8"/></svg>',
  };
  const stIcon = (name) => h('span', { class: 'st-icon', html: ST_ICON[name] });

  /**
   * The divider tabs under the view switch: the parent tree first, then one tab per
   * subtree in handle order, each edged in its tree's ink. The tab of the tree on the stage is
   * lifted as a card; the others stay flat glass, so the tree in view keeps the attention.
   */
  let subtreeSwitcherSignature, subtreeSwitcherInputs;
  let subtreeStrip, subtreeAdd, activeSubtreeTab, subtreeWorkspace;
  const subtreeTabsById = new Map();

  function applySubtreeTabInk(tab, tree) {
    return applyTreeInk(tab, tree, (style) => {
      tab.querySelector('.zt-home-seal')?.remove();
      const seal = styleSeal(style, 'zt-seal zt-home-seal');
      if (seal) tab.prepend(seal);
    });
  }
  const subtreeWorkspaceTags = [];
  function syncSubtreeOverflow(strip) {
    strip.classList?.toggle('overflow', strip.scrollLeft + strip.clientWidth < strip.scrollWidth - 1);
  }

  function renderSubtreeSwitcher(parent) {
    const bar = $('#subtree-switcher');
    const wasHidden = bar.hidden;
    const children = attachedSubtrees(parent);
    bar.hidden = !!PORTABLE || state.mode !== 'map' || !parent || (!parent.isAttached && !children.length);
    if (bar.hidden) return;
    const activeId = parent.hostId;
    const ready = attachmentReady(parent);
    const inputs = [parent.id, parent.key, parent.root, parent.role, state.connListing, state.overview,
      typeof appearanceFloor === 'function' ? appearanceFloor() : -1, deletedTrees.size];
    let rebuild = false;
    let trees, parentTitle, parentInk;
    if (!subtreeSwitcherInputs || !inputs.every((value, i) => value === subtreeSwitcherInputs[i])) {
      subtreeSwitcherInputs = inputs;
      trees = children;
      const parentTree = state.overviewTreesById.get(parent.id) ?? state.connectionTreesById.get(parent.id);
      parentTitle = parentTree?.title;
      parentInk = { ...parentTree, tree_id: parent.id, tree: parent.key, kind: parent.role };
      const styleIds = [parentInk, ...trees].map((tab) => (
        typeof effectiveTreeStyleId === 'function' ? effectiveTreeStyleId(tab.tree_id, tab.tree_style_id) : tab.tree_style_id
      ));
      const signature = JSON.stringify([parent.id, parent.key, parent.root, parent.role, parentTitle, trees, styleIds]);
      rebuild = subtreeSwitcherSignature !== signature;
      subtreeSwitcherSignature = signature;
    }
    if (rebuild) {
      subtreeTabsById.clear();
      subtreeWorkspaceTags.length = 0;
      subtreeWorkspace = null;
      activeSubtreeTab = null;
      const parentTab = applySubtreeTabInk(h('button', {
        class: 'subtree-tab parent' + (parent.role === 'literature' ? ' book' : ''),
        type: 'button', 'aria-current': activeId === parent.id ? 'location' : null,
        dataset: { treeId: parent.id, tree: parent.key },
        title: `${parent.key}${parentTitle ? ` · ${parentTitle}` : ''}`,
        onclick: () => go(parent.root),
      }, parent.role === 'literature' ? stIcon('book') : null,
      h('span', { class: 'subtree-title', text: TREE_KIND_LABEL[parent.role] + ' ' + parent.key })), parentInk);
      subtreeTabsById.set(parent.id, parentTab);
      const strip = h('div', { class: 'subtree-tabs' }, parentTab, trees.map((tree) => {
        const untitled = connectionTitle(tree) === '(untitled)';
        const workspaceTag = h('span', { class: `ws-tag ${tree.workspace}`, text: tree.workspace });
        subtreeWorkspaceTags.push([workspaceTag, tree.workspace]);
        const tab = treeMenu.wire(applySubtreeTabInk(h('button', {
          class: 'subtree-tab', type: 'button', 'aria-current': activeId === tree.tree_id ? 'location' : null,
          dataset: { treeId: tree.tree_id, tree: tree.tree },
          'aria-label': subtreeTabLabel(tree), title: connectionTooltip(tree), onclick: () => openConnTree(tree.tree),
        }, h('span', { class: 'st-num', text: `~${tree.subtree_num}` }),
        h('span', { class: 'subtree-title' + (untitled ? ' untitled' : ''), text: untitled ? 'untitled' : connectionTitle(tree) }),
        workspaceTag, tree.locked ? stIcon('lock') : null), { ...tree, kind: 'connection' }), connMenuTree(tree));
        subtreeTabsById.set(tree.tree_id, tab);
        return tab;
      }));
      const find = trees.length > 6 ? h('button', {
        class: 'subtree-tool find', type: 'button', 'aria-haspopup': 'dialog',
        title: `Find one of the ${trees.length} subtrees of ${parent.key}`, 'aria-label': 'Find a subtree',
        onclick: (event) => openSubtreePicker(event.currentTarget, 'Jump to a subtree',
          trees.map((tree) => subtreeChoice(tree, () => openConnTree(tree.tree))), true),
      }, stIcon('find'), h('span', { class: 'st-n', text: String(trees.length) })) : null;
      subtreeAdd = h('button', {
        class: 'subtree-tool add', type: 'button', 'aria-label': `New subtree of ${parent.key}`,
        onclick: () => {
          const currentParent = parentTreeContext();
          if (currentParent?.id === parent.id) newConnectionTree(currentParent).catch(fail);
        },
      }, stIcon('plus'));
      const scroll = subtreeStrip?.scrollLeft ?? 0;
      subtreeStrip = strip;
      bar.replaceChildren(...[strip, find, subtreeAdd].filter(Boolean));
      strip.scrollLeft = scroll;
      strip.addEventListener?.('scroll', () => syncSubtreeOverflow(strip));
    }
    if (subtreeWorkspace !== state.workspace) {
      subtreeWorkspace = state.workspace;
      for (const [tag, workspace] of subtreeWorkspaceTags) tag.hidden = workspace === state.workspace;
    }
    subtreeAdd.disabled = !ready;
    subtreeAdd.title = ready ? `New subtree of ${parent.key}, in ${state.workspace}` : 'Waiting for the current subtree list';
    const active = subtreeTabsById.get(activeId);
    if (active !== activeSubtreeTab || wasHidden) {
      if (active !== activeSubtreeTab) {
        activeSubtreeTab?.removeAttribute?.('aria-current');
        active?.setAttribute?.('aria-current', 'location');
        activeSubtreeTab = active;
      }
      const strip = subtreeStrip;
      if (active && active.offsetLeft < strip.scrollLeft) strip.scrollLeft = active.offsetLeft;
      if (active && active.offsetLeft + active.offsetWidth > strip.scrollLeft + strip.clientWidth) {
        strip.scrollLeft = active.offsetLeft + active.offsetWidth - strip.clientWidth;
      }
    }
    syncSubtreeOverflow(subtreeStrip);
  }

  async function mountInSubtree(card, parent, subtree) {
    const navigation = state.navigation;
    const current = () => state.navigation === navigation && state.card?.card_id === card.card_id
      && actionSubject().kind !== 'pending' && attachmentReady(parent);
    if (!current()) return;
    const dest = attachedSubtrees(parentTreeContext()).find((tree) => tree.tree_id === subtree.tree_id && tree.can_edit_tree);
    if (!dest) throw new Error(`${subtree.tree} is no longer writable here`);
    const places = state.conn?.places ?? state.homeExtras?.places;
    const existing = coordinateRows(places).find((row) => row.tree_id === dest.tree_id);
    if (existing) {
      toast(`${card.address} is already in ${dest.tree} at ${existing.coord}`);
      openStation(coordId(existing));
      return;
    }
    const tree = await connApi('get_connection_tree', { tree: dest.tree_id, limit: 1, include_connections: false });
    if (!current()) return;
    requireCoherent(tree.tree_id === dest.tree_id);
    const answer = await connWrite(`Add ${card.address} to ${tree.tree}`, 'place_card', {
      host: dest.tree_id, parent_coord_id: tree.root_coord_id, edge: 'direct', card_id: card.card_id,
    }, current);
    if (!coordId(answer)) return;
    if (answer.already_placed) {
      toast(`${card.address} is already in ${tree.tree}${answer.coord ? ` at ${answer.coord}` : ''}`);
    }
    await refresh();
    if (state.navigation === navigation && actionSubject().kind !== 'pending') openStation(coordId(answer));
  }

  /** The Table's Create menu: the three things the Cards on the Table can become (GUI-14). */
  function openCreateMenu(anchor) {
    const subtree = $('#subtree-spread');
    const choices = [
      { icon: 'plus', label: 'File as card', detail: 'a card listing them', run: () => fileSpread() },
      { icon: 'plus', label: 'Connection tree', detail: 'a new tree of them', run: () => treeFromTable() },
      ...(!subtree.hidden && !subtree.disabled ? [{ icon: 'plus', label: 'Subtree of this tree…', detail: parentTreeContext()?.key ?? '', run: () => addTableToSubtree(anchor) }] : []),
    ];
    openSubtreePicker(anchor, 'Create from the Table', choices);
  }

  function addTableToSubtree(anchor) {
    const parent = parentTreeContext();
    const navigation = state.navigation;
    const current = () => {
      const currentParent = parentTreeContext();
      return state.navigation === navigation && state.mode === 'table' && !spreads.previewing()
        && currentParent?.id === parent?.id && attachmentReady(currentParent);
    };
    if (!current()) return;
    const cards = tableCardAddresses();
    if (!cards.length) { toast('The Table is empty: lay Cards on it first (p)'); return; }
    openSubtreeMenu(anchor, parent, {
      subject: 'the Table', start: () => treeFromTable(parent),
      add: (tree) => mountTableInSubtree(cards, tree, current),
    });
  }

  async function mountTableInSubtree(cards, subtree, current) {
    if (!current()) return;
    const dest = attachedSubtrees(parentTreeContext()).find((tree) => tree.tree_id === subtree.tree_id && tree.can_edit_tree);
    if (!dest) throw new Error(`${subtree.tree} is no longer writable here`);
    const tree = await connApi('get_connection_tree', { tree: dest.tree_id, limit: 1, include_connections: false });
    if (!current()) return;
    requireCoherent(tree.tree_id === dest.tree_id);
    const answer = await connWrite(`Add Table to ${tree.tree}`, 'place_card', {
      host: dest.tree_id, parent_coord_id: tree.root_coord_id, edge: 'direct', targets: cards,
    }, current);
    if (!answer || !current()) return;
    const placed = answer.placed?.length ?? 0;
    const already = answer.already_placed?.length ?? 0;
    toast([`Added ${placed} Card${placed === 1 ? '' : 's'} to ${tree.tree}`,
      already ? `${already} already there` : null].filter(Boolean).join(' · '));
    await refresh();
  }

  /** Start a subtree with this Card, or add it to an existing subtree of the same parent. */
  function cardSubtreeChoice(card) {
    const parent = parentTreeContext();
    if (PORTABLE || !parent || !card.card_id) return null;
    return {
      why: attachmentReady(parent) ? null : 'Waiting for the current subtree list',
      open: (anchor) => {
        if (!attachmentReady(parent)) return;
        openSubtreeMenu(anchor, parent, {
          subject: 'this Card', start: () => treeFromCard(card, parent), add: (tree) => mountInSubtree(card, parent, tree),
        });
      },
    };
  }

  /** Delete a whole tree of any role: the same plan as deleting its root Card, then its word. */
  async function deleteTree(tree) {
    if (notInPortable('Deleting a tree')) return;
    const { tree_id: treeId } = tree;
    const plan = await api('delete', { at: tree.root });
    // An empty Connection tree (its root alone, nothing mounted) is deleted with one plain
    // confirmation; a tree that holds Cards still asks for its name to be typed.
    const empty = tree.kind === 'connection' && !tree.locked && tree.total_coordinates === 1 && tree.connections === 0;
    const ok = await confirmPlan(`Delete tree ${tree.root}`, plan.lines, plan.confirm, { simple: empty });
    if (!ok) return;
    const result = await api('delete', { at: tree.root, confirm: plan.confirm, plan_hash: plan.plan_hash });
    if (tree.kind === 'connection') forgetConnectionTree(treeId);
    const host = state.conn?.tree || state.tree;
    const here = host && (treeId && host.tree_id ? host.tree_id === treeId : host.tree === CONN.treeOf(tree.root));
    const navigation = state.navigation;
    const parent = parentTreeContext();
    const selected = () => state.navigation === navigation && actionSubject().kind !== 'pending';
    toast(`deleted tree ${tree.root}: ${result.deleted} card${result.deleted === 1 ? '' : 's'}`);
    if (!here || !selected()) { await refresh(); return; }
    await refresh(undefined, { followRemoved: false });
    if (selected()) {
      const survives = parent?.isAttached && (state.overviewTreesById.has(parent.id) || state.connectionTreesById.has(parent.id));
      go(survives ? parent.root : null);
    }
  }

  /** A deleted Connection tree leaves the tabs and the cabinet at once (GUI-05). The confirmed
   *  listing itself changes only when the next listing arrives; until then the deleted tree is
   *  only passed over where trees are shown (`liveTrees`). */
  function forgetConnectionTree(treeId) {
    if (!treeId || deletedTrees.has(treeId)) return;
    deletedTrees.add(treeId);
    renderRail();
    renderStage();
  }

  /** The cabinet's third section: the Connection trees of the current Workspace. */
  let connectionRailKey, connectionRailInputs;
  // A child is nested only when its parent is on the same Workspace's shelf.
  function flatConnectionTrees(workspace) {
    return connectionTrees().filter((tree) => {
      if (tree.workspace !== workspace) return false;
      const parent = state.overviewTreesById.get(tree.attached_tree_id) ?? state.connectionTreesById.get(tree.attached_tree_id);
      return parent?.workspace !== workspace || deletedTrees.has(tree.attached_tree_id);
    });
  }

  function syncConnectionDrawers() {
    const filter = $('#connection-filter')?.value?.toLowerCase() || '';
    const inputs = [state.workspace, filter, state.connListing, state.overview, deletedTrees.size];
    if (connectionRailInputs && inputs.every((item, index) => item === connectionRailInputs[index])) return;
    connectionRailInputs = inputs;
    const key = JSON.stringify([state.workspace, filter, connectionTrees().map((tree) =>
      [tree, connectionTooltip(tree), (state.overviewTreesById.get(tree.attached_tree_id)
        ?? state.connectionTreesById.get(tree.attached_tree_id))?.workspace])]);
    if (key === connectionRailKey) return;
    connectionRailKey = key;
    renderConnectionDrawers(filter);
  }

  function subdrawers(tree) {
    return attachedSubtrees({ id: tree.tree_id }).filter((child) => child.workspace === tree.workspace).map((t) => {
      const untitled = connectionTitle(t) === '(untitled)';
      const el = h('button', {
        class: 'drawer subdrawer connection' + (t.locked ? ' locked' : ''), title: connectionTooltip(t), 'aria-haspopup': 'menu',
        dataset: { subtree: t.tree },
        onclick: () => { openConnTree(t.tree); openRail(false); },
      },
        h('span', { class: 'addr', text: `~${t.subtree_num}` }),
        h('span', { class: 't' + (untitled ? ' untitled' : ''), text: untitled ? 'untitled' : connectionTitle(t) }),
        h('span', { class: 'n', text: t.locked ? 'locked' : String((t.mounted || 0) + (t.native || 0)) }));
      const menuTree = connMenuTree(t);
      decorateTreeSurface(el, menuTree, $('.addr', el));
      return treeMenu.wire(el, menuTree);
    });
  }

  function renderConnectionDrawers(filter) {
    const box = $('#connection-drawers');
    if (!box) return;
    const matches = (t) => !filter || [t.tree, t.title, t.purpose].join(' ').toLowerCase().includes(filter);
    const trees = flatConnectionTrees(state.workspace).filter((t) =>
      matches(t) || attachedSubtrees({ id: t.tree_id }).some((child) => child.workspace === t.workspace && matches(child)));
    const counts = subtreeCounts();
    box.replaceChildren(...(trees.length ? trees.flatMap((t) => {
      const el = h('button', {
        class: 'drawer connection' + (t.locked ? ' locked' : ''),
        title: connectionTooltip(t),
        'aria-haspopup': 'menu',
        dataset: { tree: t.tree, shelved: 'drawer:' + t.tree },
        onclick: () => { openConnTree(t.tree); openRail(false); },
      },
        h('span', { class: 'addr', text: t.tree }),
        h('span', { class: 't' + (connectionTitle(t) === '(untitled)' ? ' untitled' : ''), text: connectionTitle(t) }),
        h('span', { class: 'drawer-counts' }, subtreeCountPill(counts.get(t.tree_id), true),
          h('span', { class: 'n', text: t.locked ? 'locked' : String(t.total_coordinates ?? (t.mounted + t.native)) })),
        h('span', { class: 'x', text: (t.purpose ? `${t.purpose} · ` : '') + t.counts }),
      );
      const tree = connMenuTree(t);
      decorateTreeSurface(el, tree, $('.addr', el));
      return [treeMenu.wire(el, tree), ...subdrawers(t)];
    }) : [h('div', { class: 'empty-hint', text: 'No Connection trees yet — press + c.' })]));
  }

  /** A Connection tree as the tree menu takes it: its root, role, Lock state and name. */
  function connMenuTree(t) {
    return { ...t, root: t.tree, kind: 'connection', locked: !!t.locked, title: CONN.treeLabel(t), count: (t.mounted || 0) + (t.native || 0) };
  }

  /** The Coordinate list is read with the Card and host tree. */
  function homeExtras(card) {
    return h('div', { id: 'home-extras', class: 'home-extras' },
      coordinateInspector(card),
      state.lensHome && state.lensHome.focus.address === card.address ? lensPane(state.lensHome) : null,
      state.companionHome ? companionPane(state.companionHome) : null,
    );
  }

  /** n, b and del typed at a station: mount after it, mount beside it, unplace it. */
  function stationCommand(name, rest, s) {
    const root = s.edge === 'root';
    if (rest.length) {
      throw new Error(name === 'del'
        ? 'At a station, del unplaces this station; to delete a Card, open it at home first'
        : `usage at a station: ${name}`);
    }
    if (!canEditCoordinate(s)) throw new Error(state.unmappedStation ? 'The Map is unavailable for this coordinate' : 'This tree is read-only here');
    if (name === 'n') return mountHere();
    if (root) throw new Error(name === 'b' ? 'The root takes no Side branch' : 'The root stays');
    if (name === 'b') return mountHere(undefined, true);
    if (s.is_filing ?? s.origin === 'native') throw new Error('Use the Reader to choose a replacement Filing Coordinate.');
    return unplaceStation(s);
  }

  // --------------------------------------------------------------- routing
  const opensConnectionLocation = (address, overview = state.overview) => !address.includes('#')
    && (!PORTABLE || address.includes('/') || address === overview?.trees?.[0]?.tree);
  let goSequence = 0;
  async function go(address, { requireTarget = false } = {}) {
    const sequence = ++goSequence;
    // A Connection-tree root, a coordinate or a station bookmark opens the station view.
    if (address && /\+\d+$/.test(address)) return go(address.split('+')[0], { requireTarget });
    if (address && /^place:/.test(address)) return openStation(address.slice(6));
    const connection = CONN.roleOf(address) === 'connection';
    if (connection && opensConnectionLocation(address)) return openConnTree(address);
    const occurrence = address && state.byCoordId.get(state.tree?.byCoord?.get(address));
    if (occurrence && occurrence.is_filing === false && !state.byAddress.has(address)) {
      return openStation(coordId(occurrence));
    }
    if (address && !connection && !lookupNode(address)) {
      const navigation = state.navigation;
      const before = location.hash;
      let target;
      try {
        target = await resolveTarget(address);
      } catch (error) {
        if (sequence !== goSequence || state.navigation !== navigation || location.hash !== before) return;
        if (requireTarget) throw error;
      }
      if (sequence !== goSequence || state.navigation !== navigation || location.hash !== before) return;
      if (target?.coord_id) return openStation(target.coord_id);
      if (target?.exists !== false && target?.address) address = target.address;
      else if (requireTarget) throw new Error(`target \`${address}\` does not exist`);
    }
    const hash = address ? '#/card/' + enc(address) : '#/';
    if (location.hash === hash) route();
    else location.hash = hash;
  }

  const lensLoads = ZtLayout.latestOnly();
  const carrierLoads = ZtLayout.latestOnly();
  const pointerLoads = ZtLayout.latestOnly();
  let pointerAbort = null;

  function readerRequest(lane) {
    const seq = lane.begin();
    const { navigation, card, tree } = state;
    return () => lane.isLatest(seq) && state.navigation === navigation && state.card === card
      && state.tree === tree && actionSubject().kind !== 'pending';
  }

  async function route({ reconcile = false } = {}) {
    const generation = archiveReadGeneration;
    if (!reconcile) closeSubtreePicker();
    const hash = location.hash;
    let parsed;
    try { parsed = CONN.parseHash(hash); } catch (error) { fail(error); return; }
    if (parsed.kind === 'root' && !state.overview) return;
    const seq = pointerLoads.begin();
    if (pointerAbort) pointerAbort.abort();
    pointerAbort = new AbortController();
    const signal = pointerAbort.signal;
    const navigation = reconcile && state.navigation?.hash === hash
      ? state.navigation : { hash, pending: true, pendingTarget: null };
    state.navigation = navigation;
    const current = () => generation === archiveReadGeneration && pointerLoads.isLatest(seq) && location.hash === navigation.hash;
    try {
      const pointer = parsed.value;
      if (pointer && /\+\d+$/.test(pointer)) { go(pointer.split('+')[0]); return; }
      const connection = CONN.roleOf(pointer) === 'connection';
      if (hash !== state.routeHash) finder.close();
      const target = parsed.kind === 'place' ? 'place:' + pointer : pointer;
      if (!reconcile) {
        nav.arrive(target);
        showPending(target, seq);
      }
      for (let attempt = 0; current(); attempt++) {
        const revision = cardRevision();
        let selection;
        try {
          selection = await readSelection(parsed, signal, state.overview, { fresh: reconcile || attempt > 0, deferMap: true });
          if (!current()) return;
          const host = selection.conn?.tree || selection.tree;
          if (host) requireCoherent(!archiveResetMoved(host));
          if (selection.hash && selection.hash !== hash) {
            history.replaceState(history.state, '', selection.hash);
            navigation.hash = location.hash;
            const dest = CONN.parseHash(navigation.hash);
            nav.arrive(dest.kind === 'place' ? 'place:' + dest.value : dest.value);
          }
          navigation.pending = false;
          commitReader(selection, navigation.hash);
          renderAll();
          if (selection.loadMap) {
            showPending(null);
            const selected = () => current() && !signal.aborted && state.navigation === navigation
              && state.routeHash === navigation.hash && state.card === selection.card && !state.prepared;
            const { kind, entry: prepared, error } = await selection.loadMap(selected);
            if (!selected() || kind === 'superseded') return;
            if (kind === 'failed') {
              state.stationPending = false;
              if (selection.attachMap) {
                state.unmappedStation = selection.unmappedStation;
                paintReader();
              }
              warnBackgroundRead('Could not load the Map for the open Card.', error);
            } else if (selection.attachMap) {
              const mapped = selection.attachMap(prepared);
              if (mapped.hash && mapped.hash !== navigation.hash) {
                history.replaceState(history.state, '', mapped.hash);
                navigation.hash = location.hash;
                nav.arrive('place:' + coordId(mapped.station));
              }
              commitReader(mapped, navigation.hash);
              renderAll();
            } else {
              setMapTree(prepared);
              renderTopbar();
              if (state.overview) renderRail();
              renderStage();
              paintReaderMapDetails(selection.card);
            }
          }
          return;
        } catch (error) {
          if (!current()) return;
          if (error.code === 'archive_moved') {
            if (parsed.kind === 'card') {
              const via = connection && pointer.includes('#') ? undefined : state.card?.model?.head?.address;
              evictCardRead(pointer, via, revision);
            }
            const treeId = selection?.prepared?.treeId ?? (parsed.kind === 'card' ? addressTree(pointer) : null);
            if (treeId) preparedTrees.delete(treeId);
            if (!reconcile && attempt < 2) {
              if (error.refreshCatalog) await refresh();
              continue;
            }
          }
          if (reconcile && parsed.kind === 'place' && /Coordinate removed/.test(error.message)) {
            const host = state.conn?.tree ?? state.tree ?? state.readerHost;
            if (host) go(host.root ?? (host.role === 'topic' ? host.tree + '/0' : host.tree));
            return;
          }
          if (parsed.kind !== 'card' || !missingCardRead(error)) throw error;
          const target = await resolveTarget(pointer, signal).catch(() => null);
          if (!current()) return;
          if (target?.coord_id) { openStation(target.coord_id); return; }
          fail(error);
          if (!nav.skipMissing()) {
            const ancestor = await knownAncestor(pointer, target, signal);
            if (current()) go(ancestor);
          }
          return;
        }
      }
    } catch (error) {
      if (!current()) return;
      if (reconcile) warnBackgroundRead('Could not reconcile the selected location.', error);
      else if (error?.name !== 'AbortError') fail(error);
      if (navigation.pending) {
        history.replaceState(history.state, '', state.routeHash || '#');
        state.routeHash = navigation.hash = location.hash;
        const restored = CONN.parseHash(navigation.hash);
        nav.arrive(restored.kind === 'place' ? 'place:' + restored.value : restored.value);
        if (state.overview && !state.card && !state.conn) renderAll();
      }
    } finally {
      if (pointerLoads.isLatest(seq) && state.navigation === navigation) {
        const restart = navigation.pending && generation !== archiveReadGeneration && location.hash === navigation.hash;
        navigation.pending = false;
        if (restart) await route();
        else showPending(null);
      }
    }
  }

  const missingCardRead = (error) => error.status === 404 || (error.status === 400 && /does not exist|not in this portable export/i.test(error.message));

  const missingNodes = new Set();
  const resolvingNodes = new Map();
  let resolveGeneration = 0;
  const resolveUnavailable = (error) => error.status === 404 || (PORTABLE && error.status === 409)
    || (error.status === 400 && /unknown endpoint/.test(error.message));

  function cardSummary(card, node) {
    const outbound = (card.outbound || []).filter((link) => !link.broken);
    const styleIds = cardStyleIds(card);
    return {
      ...node, address: card.address, tree: card.tree, title: card.title, workspace: card.workspace,
      card_id: card.card_id ?? node?.card_id, archive_revision: card.archive_revision, content_revision: card.content_revision,
      kind: card.kind, type: card.type, facet: card.facet, emphasis: card.emphasis, level: card.level, form: card.form,
      ...(styleIds !== null ? { style_ids: styleIds } : {}), styles: card.styles ?? node?.styles,
      home_tree_key: card.home_tree_key,
      tree_style_id: card.tree_style_id, home_tree_id: card.home_tree_id, home_role: card.home_role, home_hue: card.home_hue,
      can_style_card: card.can_style_card,
      term: card.term, term_role: card.term_facts?.role ?? node?.term_role,
      edge: node?.edge ?? (card.context === 'tree-root' ? 'root' : undefined),
      parent: node?.parent ?? card.parent?.address, excerpt: node?.excerpt ?? card.body?.trim().slice(0, 200),
      links: node?.links ?? outbound.map((link) => link.address),
      term_use_targets: node?.term_use_targets ?? outbound.filter((link) => link.form === 'term' || link.ordinary_and_term).map((link) => link.address),
      ordinary_and_term: node?.ordinary_and_term ?? outbound.filter((link) => link.ordinary_and_term).map((link) => link.address),
      inbound: card.inbound_count ?? node?.inbound ?? card.inbound?.length,
    };
  }

  function rememberResolved(target, row) {
    if (target.startsWith('place:')) return;
    if (row?.exists === false) {
      missingNodes.add(target);
      return;
    }
    const node = row?.summary ? { ...row, ...row.summary } : row?.node ? { ...row, ...row.node } : row;
    if (!node?.address || (node.coord_id && !node.kind)) return;
    rememberCardAppearance(node);
    missingNodes.delete(target);
    const prev = state.resolvedCache.get(node.address);
    const hasSummary = Array.isArray(node.links);
    if (!hasSummary && prev && !prev.thin) return;
    state.resolvedCache.set(node.address, hasSummary
      ? { ...node, kinds: ordinaryKinds(node), thin: false }
      : { ...node, kinds: ordinaryKinds(node), thin: true });
  }

  // Older portable exports and services can still read a Card or look up an explicit Coordinate.
  async function legacyResolve(target, signal, includeCoordinate) {
    if (target.startsWith('place:')) {
      const listed = await connApi(coordinateRead(), { at: target }, signal);
      const row = coordinateRows(listed).find((p) => coordId(p) === target.slice(6));
      if (!row) return { exists: false };
      const status = row.status ?? 'live';
      const host = row.tree ?? CONN.treeOf(row.host ?? row.coord);
      return { exists: true, coord_id: coordId(row), card_id: row.card_id, status,
        address: status === 'live' ? row.home_address : null, host_tree: host,
        host_tree_id: row.tree_id, host_role: row.tree_role ?? CONN.roleOf(host),
        archive_revision: listed.archive_revision, legacy: !PORTABLE };
    }
    if (PORTABLE && state.overview?.trees[0]) {
      const entry = await readTree(state.overview.trees[0].tree, cardRevision(), signal);
      const node = entry.byAddress.get(target);
      if (node) return { ...node, exists: true };
    } else {
      try {
        const card = await api('card?at=' + enc(target), undefined, signal);
        return { ...cardSummary(card), exists: true };
      } catch (error) {
        if (!missingCardRead(error)) throw error;
      }
    }
    if (includeCoordinate) {
      const listed = await connApi(coordinateRead(), { at: target }, signal).catch(() => null);
      const occurrence = coordinateRows(listed).find((row) => row.coord === target);
      if (occurrence) return { exists: true, coord_id: coordId(occurrence) };
    }
    return { exists: false };
  }

  async function resolveTarget(target, signal) {
    const generation = resolveGeneration;
    let row = await api('resolve?at=' + enc(target), undefined, signal).catch((error) => {
      if (!resolveUnavailable(error)) throw error;
      requireCoherent(generation === resolveGeneration && !signal?.aborted);
      return legacyResolve(target, signal, true);
    });
    if (!PORTABLE && target.startsWith('place:') && row?.exists && !('status' in row && 'host_tree' in row)) {
      requireCoherent(generation === resolveGeneration && !signal?.aborted);
      row = await legacyResolve(target, signal, true);
    }
    if (generation === resolveGeneration && !signal?.aborted) rememberResolved(target, row);
    return row;
  }

  async function hydrateInBatches(items, read, current) {
    const results = [];
    for (let i = 0; i < items.length && current(); i += 4) {
      const batch = await Promise.all(items.slice(i, i + 4).map(read));
      for (const result of batch) results.push(result);
    }
    return results;
  }

  let resolveHydrationTail = Promise.resolve();
  function hydrateNodes(addresses) {
    const unknown = [...new Set(addresses)].filter(needsSummary);
    const missing = unknown.filter((at) => !resolvingNodes.has(at));
    if (missing.length) {
      const generation = resolveGeneration;
      const archiveGeneration = archiveReadGeneration;
      const current = () => archiveGeneration === archiveReadGeneration && generation === resolveGeneration;
      const flight = resolveHydrationTail.then(async () => {
        if (!current()) return false;
        let results;
        try {
          const batches = [];
          // The service bounds a resolve request to 400 targets.
          for (let i = 0; i < missing.length; i += 400) batches.push(missing.slice(i, i + 400));
          results = await hydrateInBatches(batches, async (batch) => {
            const data = await api('resolve?ats=' + batch.map(enc).join(','));
            return { addresses: batch, resolved: data.resolved ?? data, archive_revision: data.archive_revision,
              content_revision: data.content_revision, styles: data.styles };
          }, current);
        } catch (error) {
          if (!resolveUnavailable(error)) throw error;
          const portableTree = PORTABLE && state.overview?.trees[0]?.tree;
          let resolved;
          if (portableTree) {
            const entry = await readTree(portableTree, cardRevision());
            resolved = missing.map((at) => entry.byAddress.get(at));
          } else {
            resolved = await hydrateInBatches(missing, (at) => legacyResolve(at, undefined, false), current);
          }
          results = [{ addresses: missing, resolved }];
        }
        if (!current()) return false;
        let changed = false;
        for (const { addresses: batch, resolved, archive_revision, content_revision, styles } of results) {
          if (content_revision != null && state.contentRevision != null && content_revision !== state.contentRevision) {
            watchForChanges();
            continue;
          }
          registerStyles(styles, archive_revision);
          for (const [index, at] of batch.entries()) {
            if (Array.isArray(resolved) || Object.hasOwn(resolved, at)) {
              rememberResolved(at, (Array.isArray(resolved) ? resolved[index] : resolved[at]) ?? { exists: false });
              changed ||= Boolean(lookupNode(at)) || missingNodes.has(at);
            }
          }
        }
        return changed;
      }).finally(() => {
        for (const at of missing) if (resolvingNodes.get(at) === flight) resolvingNodes.delete(at);
      });
      resolveHydrationTail = flight.catch(() => {});
      for (const at of missing) resolvingNodes.set(at, flight);
    }
    return Promise.all(new Set(unknown.map((at) => resolvingNodes.get(at)))).then((changed) => changed.some(Boolean));
  }

  function needsSummary(address) {
    if (!address || missingNodes.has(address)) return false;
    const node = lookupNode(address);
    return !node || node === state.overviewRoots.get(address) || Boolean(node.thin);
  }

  async function knownAncestor(pointer, resolved, signal) {
    if (resolved && Object.hasOwn(resolved, 'ancestor')) return resolved.ancestor?.address ?? resolved.ancestor ?? null;
    let ancestor = parentOf(pointer);
    while (ancestor && !signal?.aborted) {
      if (lookupNode(ancestor)) return ancestor;
      const target = await resolveTarget(ancestor, signal).catch(() => null);
      if (target?.address && target.exists !== false) return target.address;
      if (target?.ancestor) return target.ancestor.address ?? target.ancestor;
      ancestor = parentOf(ancestor);
    }
    return null;
  }

  async function readSelection(parsed, signal, overview = state.overview, options = {}) {
    if (parsed.kind === 'root') return {};
    const generation = archiveReadGeneration;
    const revision = overviewContentRevision(overview) ?? cardRevision();
    const treeRead = (id, revision, readOptions = options) => {
      requireCoherent(generation === archiveReadGeneration);
      return readTree(id, revision, signal, overview, readOptions);
    };
    if (parsed.kind !== 'card') return readStation(parsed, treeRead, signal, revision, options);
    const pointer = parsed.value;
    const connection = CONN.roleOf(pointer) === 'connection';
    const handle = connection && pointer.includes('#');
    if (connection && opensConnectionLocation(pointer, overview)) {
      return readStation({ kind: 'conn', value: pointer }, treeRead, signal, revision, options);
    }
    // A part shared by several models opens as a member of the model the reader came from.
    const via = state.card?.model?.head?.address;
    const deferMap = options.deferMap && !PORTABLE;
    const mapOptions = { ...options, readerMap: !PORTABLE };
    const predictedTree = handle ? null : PORTABLE ? overview?.trees?.[0]?.tree : pointer.includes('/') ? addressTree(pointer)
      : ((overview === state.overview ? state.overviewTreesById.has(pointer) : overview?.trees.some((tree) => tree.tree === pointer))
        ? pointer : null);
    const cardRead = handle ? readCardWithPlaces(pointer, undefined, revision, signal, options) : options.fresh
      ? readCardWithPlaces(pointer, via, revision, signal, options)
      : readCardWithPlaces(pointer, via, revision, signal);
    // The guessed request may fail for an alias. Only the tree named by the Card can be attached.
    const guessed = predictedTree ? treeRead(predictedTree, revision, mapOptions) : null;
    guessed?.catch(() => {});
    const card = await cardRead;
    requireCoherent(generation === archiveReadGeneration && !signal?.aborted);
    const filing = card.places?.find((place) => place.is_filing);
    const rememberHandle = () => {
      if (handle && card.address !== pointer && generation === archiveReadGeneration && !signal?.aborted
        && cardCache.revision === revision && cardRevision() === revision && sameContentRevision(card, revision)) {
        lruSet(cardCache.cards, cardReadKey(revision, card.address, undefined, true), cardRead, MAX_CARD_CACHE);
      }
    };
    const homeTree = PORTABLE ? (overview?.trees?.[0]?.tree ?? card.tree) : (filing?.tree ?? card.home_tree_key ?? card.tree);
    const cardContentRevision = contentRevisionOf(card);
    const inlinePlaces = Array.isArray(card.places)
      ? { coordinates: card.places, archive_revision: card.archive_revision, content_revision: card.content_revision, styles: card.styles } : null;
    const first = (homeTree === predictedTree && guessed ? guessed : treeRead(homeTree, cardContentRevision, mapOptions));
    const host = { tree: homeTree, tree_id: filing?.tree_id ?? card.home_tree_id, tree_rev: filing?.host_tree_rev,
      role: filing?.tree_role ?? CONN.roleOf(homeTree) };
    const matches = (entry) => readerMapMatches(entry, card, filing, homeTree);
    const loadMap = selectionMapRead(first, treeRead, homeTree, cardContentRevision, mapOptions, matches);
    const asStation = !PORTABLE && host.role === 'connection' && filing != null;
    const toStation = asStation ? (entry) => stationSelection(entry, entry.byCoordId.get(coordId(filing)), card) : null;
    rememberHandle();
    const cached = !options.fresh && cachedTree(homeTree, cardContentRevision);
    if (cached && matches(cached)) {
      if (toStation) return toStation(cached);
      if (!PORTABLE && inlinePlaces) {
        return { pointer: card.address, card, tree: cached.preparedTree, prepared: cached,
          homeExtras: { address: card.address, places: inlinePlaces }, workspace: cached.rawTree.workspace ?? card.workspace,
          hash: handle ? '#/card/' + enc(card.address) : null };
      }
    }
    if (deferMap && inlinePlaces) {
      const selection = deferredSelection(card, filing, host, loadMap, toStation);
      if (asStation) selection.hash = CONN.stationHash(coordId(filing));
      else if (handle) selection.hash = '#/card/' + enc(card.address);
      return selection;
    }
    const [{ entry: prepared }, places] = await Promise.all([
      loadMap(() => generation === archiveReadGeneration && !signal?.aborted),
      inlinePlaces ?? connApi(coordinateRead(), { at: card.address }, signal),
    ]);
    requireCoherent(!!prepared && sameReadRevision(places, card));
    const tree = prepared.preparedTree;
    const homeCoordId = tree.byCoord?.get(card.address);
    const station = tree.byId?.get(PORTABLE ? tree.byHome?.get(card.address) ?? homeCoordId : homeCoordId);
    if (toStation) return toStation(prepared);
    if (PORTABLE && prepared.role === 'connection' && station) return stationSelection(prepared, station, card);
    return { pointer: card.address, card, tree, prepared, station,
      activeCoordId: PORTABLE && station?.coord !== card.address ? coordId(station) : null,
      homeExtras: { address: card.address, places }, workspace: tree.workspace ?? card.workspace,
      hash: handle ? '#/card/' + enc(card.address) : null };
  }

  function deferredSelection(card, place, readerHost, loadMap, attachMap) {
    const places = { coordinates: card.places ?? [], archive_revision: card.archive_revision,
      content_revision: card.content_revision, styles: card.styles };
    // Inline Places identify the selection even if the Map fails. Structure edits require the Map.
    const unmappedStation = attachMap ? { ...place, placement_id: coordId(place), can_edit_coordinate: false,
      can_edit_card: place?.can_edit_card ?? card.writable } : null;
    return { pointer: card.address, card, homeExtras: { address: card.address, places },
      workspace: place?.host_workspace ?? card.workspace, readerHost, loadMap, attachMap, unmappedStation };
  }

  function selectionMapRead(first, treeRead, key, revision, options, matches) {
    // Observe a speculative failure even if the Reader has already navigated away.
    const initial = first.catch((error) => {
      if (PORTABLE) throw error;
      return null;
    });
    initial.catch(() => {});
    return async (selected) => {
      const entry = await initial;
      if (!selected()) return { kind: 'superseded' };
      if (entry && matches(entry)) return { kind: 'ready', entry };
      if (!PORTABLE) {
        try {
          const fresh = await treeRead(key, revision, { ...options, fresh: true, readerMap: true });
          if (!selected()) return { kind: 'superseded' };
          if (matches(fresh)) return { kind: 'ready', entry: fresh };
        } catch (error) {
          return selected() ? { kind: 'failed', error } : { kind: 'superseded' };
        }
      }
      return { kind: 'failed', error: new Error('The Map does not match the selected Card or coordinate.') };
    };
  }

  function readerMapMatches(entry, card, filing, homeTree) {
    const tree = entry.rawTree;
    if (PORTABLE) return entry.treeId === homeTree && sameContentRevision(tree, contentRevisionOf(card));
    if (entry.treeId !== homeTree || (card.home_tree_id != null && tree.tree_id != null && card.home_tree_id !== tree.tree_id)
      || !cardHostMatches(card, tree, filing)) return false;
    const filingId = coordId(filing);
    const station = entry.byCoordId.get(filingId ?? entry.byCoord.get(card.address));
    if (filingId != null && !PORTABLE && !station?.is_filing) return false;
    return !station || stationMatches(card, station, tree);
  }

  function crossingFamily() {
    const id = state.readerHost?.tree_id;
    const host = state.overviewTreesById.get(id) ?? state.connectionTreesById.get(id);
    return parentTreeContext()?.id ?? host?.attached_tree_id ?? id ?? state.tree?.tree;
  }

  function commitReader(selection, hash) {
    const previousCrossingHost = crossingFamily();
    const { card = null, prepared = null, conn = null, pointer = null, activeCoordId = null, homeExtras = null, workspace } = selection;
    cachePreparedTree(prepared);
    Object.assign(state, { card, conn, pointer, activeCoordId, homeExtras, readerHost: selection.readerHost ?? null,
      stationPending: !!selection.attachMap, unmappedStation: null, routeHash: hash, lensHome: null, companionHome: null });
    if (selection.conn || selection.activeCoordId || !selection.card) state.excursion = null;
    setMapTree(prepared);
    const crossingHost = crossingFamily();
    if (crossingHost !== previousCrossingHost) state.crossSourceTreeId = null;
    if (card) {
      rememberCardAppearance(card);
      registerStyles(homeExtras?.places?.styles, homeExtras?.places?.archive_revision ?? card.archive_revision);
      const summary = cardSummary(card, lookupNode(card.address));
      if (!prepared?.byAddress.has(card.address)) state.resolvedCache.set(card.address, summary);
      nav.remember(CONN.parseHash(hash), summary);
    }
    if (workspace && workspace !== state.workspace) setWorkspace(workspace);
  }

  // The wait for a Card, shown where the reader already looks (#254): after 300 ms the reader
  // fades like a sheet being put away, a pencil line runs along its top edge, and the Map lifts
  // the Card asked for; from 5 s a quiet line names the address. `showPending(null)` clears it.
  let pendingTimers = [];
  let pendingTab = null;
  function markPendingTab() {
    const navigation = state.navigation;
    const target = navigation?.pending && navigation.pendingTarget;
    const switcher = $('#subtree-switcher');
    let next = null;
    if (target && !switcher.hidden) {
      let tree, treeId;
      if (target.startsWith('place:')) {
        const id = target.slice(6);
        let occurrence = state.byCoordId.get(id);
        for (const entry of preparedTrees.values()) {
          if (occurrence) break;
          if (entry.generation === archiveReadGeneration) occurrence = entry.byCoordId.get(id);
        }
        treeId = occurrence?.tree_id ?? navigation.pendingHost?.treeId;
        tree = occurrence ? occurrence.tree || CONN.treeOf(occurrence.coord) : navigation.pendingHost?.tree;
      } else {
        tree = CONN.treeOf(target);
      }
      next = subtreeTabsById.get(treeId) ?? (tree ? $(`.subtree-tab[data-tree="${CSS.escape(tree)}"]`, switcher) : null);
    }
    if (next !== pendingTab) {
      pendingTab?.classList.remove('pending-target');
      next?.classList.add('pending-target');
      pendingTab = next;
    }
  }

  function showPending(address, seq) {
    for (const timer of pendingTimers) clearTimeout(timer);
    pendingTimers = [];
    const reader = $('#reader');
    reader.classList.remove('pending', 'slow');
    reader.querySelector('.reader-wait')?.remove();
    const navigation = state.navigation;
    if (navigation) navigation.pendingTarget = null;
    map.markPending();
    markPendingTab();
    if (!address || !navigation) return;
    const started = performance.now();
    const mark = () => {
      if (!pointerLoads.isLatest(seq) || !navigation.pending) return;
      const stage = ZtLayout.pendingStage(performance.now() - started);
      if (stage === 'none') return;
      reader.classList.add('pending');
      navigation.pendingTarget = address;
      map.markPending();
      markPendingTab();
      if (stage === 'slow' && !reader.classList.contains('slow')) {
        reader.classList.add('slow');
        reader.prepend(h('p', { class: 'reader-wait', role: 'status', text: `The box is busy · fetching ${address}` }));
      }
    };
    // Two one-shot marks, at the two stages: no polling loop of its own.
    pendingTimers = [setTimeout(mark, 300), setTimeout(mark, 5000)];
  }

  function prunePreparedTrees(overview, prints) {
    for (const [id, entry] of preparedTrees) {
      const summary = state.overviewTreesById.get(entry.treeUuid ?? id);
      const listing = state.connListing;
      const listed = state.connectionTreesById.get(entry.treeUuid ?? id);
      const listingCurrent = listing && (overview.connection_list_writes == null
        || listing.connectionListWrites >= overview.connection_list_writes);
      const next = summary ?? listed;
      const removed = entry.role === 'connection' ? listingCurrent && !next : !summary;
      const moved = next?.tree_rev != null && entry.rawTree.tree_rev != null
        ? entry.rawTree.tree_rev < next.tree_rev
        : !sameContentRevision(entry, overviewContentRevision(overview))
          || (prints[id] != null && entry.fingerprint != null && prints[id] !== entry.fingerprint);
      if (entry.generation !== archiveReadGeneration || removed || moved) preparedTrees.delete(id);
    }
  }

  function takeConnectionListing(listing, overview = state.overview) {
    const archiveId = archiveIdOf(listing) ?? archiveIdOf(overview);
    const resetGen = listing.reset_gen ?? overview?.reset_gen ?? state.resetGen;
    const connectionListWrites = listing.connection_list_writes ?? overview?.connection_list_writes;
    if (!Array.isArray(listing.trees) || archiveResetMoved(listing)
      || (state.connListing?.connectionListWrites != null
        && connectionListWrites < state.connListing.connectionListWrites)) return false;
    const byId = new Map(), byParent = new Map(), counts = new Map();
    for (const tree of listing.trees) {
      byId.set(tree.tree_id ?? tree.tree, tree);
      if (tree.attached_tree_id == null) continue;
      if (!byParent.has(tree.attached_tree_id)) byParent.set(tree.attached_tree_id, []);
      byParent.get(tree.attached_tree_id).push(tree);
    }
    for (const [id, trees] of byParent) {
      trees.sort((a, b) => a.subtree_num - b.subtree_num);
      counts.set(id, trees.length);
    }
    const connListing = { archiveId, resetGen, connectionListWrites, archiveRevision: listing.archive_revision, trees: listing.trees };
    Object.assign(state, { connListing,
      connectionTreesById: byId, subtreesByParentId: byParent, subtreeCountsByParentId: counts });
    registerStyles(listing.styles, listing.archive_revision);
    for (const tree of listing.trees) rememberTreeAppearance({ ...tree, archive_revision: listing.archive_revision });
    return true;
  }

  let connectionListingFlight;
  function refreshConnectionListing(overview) {
    const generation = archiveReadGeneration;
    const writes = overview.connection_list_writes;
    if (connectionListingFlight?.generation === generation && connectionListingFlight.writes === writes) {
      return connectionListingFlight.promise;
    }
    const flight = { generation, writes };
    connectionListingFlight = flight;
    flight.promise = connApi('list_connection_trees', { sort: 'recent' }).then((listing) => {
      if (generation !== archiveReadGeneration || (writes == null && connectionListingFlight !== flight)
        || !takeConnectionListing(listing, overview)) return false;
      prunePreparedTrees(state.overview, state.prints);
      renderTopbar();
      renderRail();
      if (!state.navigation?.pending) renderStage();
      return true;
    }).finally(() => { if (connectionListingFlight === flight) connectionListingFlight = null; });
    return flight.promise;
  }

  function takeOverview(overview, prints) {
    const revision = overviewContentRevision(overview);
    const changed = overviewContentMoved(overview);
    if (changed) clearCardCache(revision);
    if (changed && state.overview) {
      resolveGeneration++;
      state.resolvedCache.clear();
      missingNodes.clear();
      resolvingNodes.clear();
    }
    if (changed) sky.invalidate();
    if (overview.locks !== state.locksPrint || JSON.stringify(overview.lock_integrity) !== JSON.stringify(state.lockIntegrity)) {
      state.locks = null;
      locksGeneration++;
    }
    state.locksPrint = overview.locks;
    state.activeLocks = overview.active_locks || [];
    state.lockIntegrity = overview.lock_integrity;
    state.overview = overview;
    state.contentRevision = revision;
    state.resetGen = overview.reset_gen ?? 0;
    state.archiveId = archiveIdOf(overview) ?? state.archiveId;
    if (!staleAppearance(overview.revision)) {
      if (overview.styles) replaceStyles(new Map(Object.entries(overview.styles)), overview.revision);
      if (changed) state.treeMeta = new Map();
      for (const tree of overview.trees) rememberTreeAppearance({ ...tree, archive_revision: overview.revision });
    }
    state.overviewTreesById = new Map();
    for (const tree of overview.trees) {
      state.overviewTreesById.set(tree.tree, tree);
      if (tree.tree_id) state.overviewTreesById.set(tree.tree_id, tree);
    }
    state.overviewRoots = new Map(overview.trees.map((tree) => [tree.root, rootSummary(tree)]));
    state.prints = prints;
    state.revision = Math.max(state.revision ?? 0, overview.revision ?? 0);
    state.fingerprint = overview.fingerprint;
    paintLocks();
    applyFeatures(overview);
  }

  /** Refresh after a local write using the same scoped updates as the overview poll. */
  async function refresh(initialOverview, { followRemoved = true } = {}) {
    const generation = archiveReadGeneration;
    const overview = initialOverview ?? await api('overview');
    if (generation === archiveReadGeneration) return updateFromOverview(overview, { followRemoved });
  }

  function reconcileSelection({ changed, reset, followRemoved }) {
    const navigation = state.navigation;
    const hash = state.routeHash;
    if (reset && navigation?.pending) return route();
    if (!navigation || navigation.pending || hash !== location.hash) return;
    const host = state.conn?.tree ?? state.tree ?? state.readerHost;
    const filing = state.card?.places?.find((place) => place.is_filing);
    const id = host?.tree_id ?? filing?.tree_id ?? state.card?.home_tree_id;
    const key = host?.tree ?? filing?.tree ?? state.card?.tree;
    if (key == null) return;
    const summary = state.overviewTreesById.get(id ?? key);
    const listed = state.connectionTreesById.get(id ?? key);
    const isConnection = (host?.role ?? filing?.tree_role ?? CONN.roleOf(key)) === 'connection';
    const listingCurrent = state.connListing && (state.overview.connection_list_writes == null
      || state.connListing.connectionListWrites >= state.overview.connection_list_writes);
    const catalogHasConnections = state.overview.connection_list_writes != null;
    const removed = isConnection && !catalogHasConnections ? listingCurrent && !listed && !summary : !summary;
    if (removed && (changed || isConnection || reset)) {
      if (followRemoved) {
        const parent = parentTreeContext();
        return go(parent?.isAttached && (state.overviewTreesById.has(parent.id) || state.connectionTreesById.has(parent.id))
          ? parent.root : null);
      }
      return;
    }
    const oldRev = host?.tree_rev ?? filing?.host_tree_rev;
    const nextRev = Math.max(summary?.tree_rev ?? -1, listed?.tree_rev ?? -1);
    if (reset || (oldRev != null && nextRev >= 0 ? nextRev > oldRev
      : changed && !sameContentRevision(host ?? state.card, state.contentRevision))) {
      return route({ reconcile: true });
    }
  }

  async function updateFromOverview(overview, { followRemoved = true } = {}) {
    const reset = archiveResetMoved(overview);
    if (!reset && overview.revision < state.overview?.revision) return;
    const initial = !state.overview || reset;
    if (reset) resetArchiveView(overview.reset_gen);
    const changed = overviewContentMoved(overview);
    const locksMoved = overview.locks !== state.locksPrint
      || JSON.stringify(overview.lock_integrity) !== JSON.stringify(state.lockIntegrity);
    const prints = treePrints(overview);
    takeOverview(overview, prints);
    prunePreparedTrees(overview, prints);
    renderTopbar();
    renderRail();
    if (!state.navigation?.pending && (initial || locksMoved || (changed && (state.mode !== 'map' || !state.tree)))) {
      renderStage();
      if (locksMoved && state.card) paintReader();
    }
    const listingMoved = !state.connListing || (overview.connection_list_writes == null ? changed
      : state.connListing.connectionListWrites == null
        || overview.connection_list_writes > state.connListing.connectionListWrites);
    const listing = listingMoved ? refreshConnectionListing(overview) : null;
    // The live catalog can identify dirty trees immediately. Older catalogs need the listing
    // to identify a selected Connection tree that was removed.
    const selection = async () => {
      if (listing && state.conn?.tree && overview.connection_list_writes == null) {
        await listing.catch(() => {});
        if (state.overview !== overview) return;
      }
      await reconcileSelection({ changed, reset, followRemoved });
    };
    const results = await Promise.allSettled([
      listing,
      syncSpreadsIfNeeded(overview),
      needsAppearanceBindings(overview) ? syncAppearanceBindings() : null,
      selection(),
    ]);
    const requests = ['Connection listing', 'Spreads', 'Appearance bindings', 'Selection reconciliation'];
    results.forEach((result, index) => {
      if (result.status === 'rejected') warnBackgroundRead(`${requests[index]} refresh failed.`, result.reason);
    });
    if (state.overview === overview && !state.navigation) route();
    if (results[0].status === 'rejected' && !state.connListing && results[0].reason?.name !== 'AbortError') throw results[0].reason;
    return true;
  }

  // --------------------------------------------------------------- history
  /**
   * Back and forward through the places the Pointer has been, as a file browser does
   * (mirrors the session's `back` / `fwd`). Every move of the Pointer is one browser history
   * entry, so the mouse's back button and Alt+← step through the same list. Each entry
   * carries its index; this tab remembers the address at each index, so the buttons can
   * name their step and the search tray can show the cards visited last.
   */
  const nav = (() => {
    let index = 0;
    let trail = [];
    let booted = false;
    let step = 0; // -1 or +1 while the Pointer arrives by back or forward, else 0
    try {
      const saved = JSON.parse(sessionStorage.getItem('zt-nav') || 'null');
      if (saved && Array.isArray(saved.trail)) trail = saved.trail;
      if (Array.isArray(saved?.visited)) {
        for (const [key, summary] of saved.visited.slice(-32)) state.visitedMeta.set(key, summary);
      }
    } catch { /* no session storage */ }
    const save = () => {
      try { sessionStorage.setItem('zt-nav', JSON.stringify({ trail, visited: [...state.visitedMeta] })); } catch { /* private mode */ }
    };
    const meta = (address) => lookupNode(address) || state.visitedMeta.get(address);
    const label = (address) => {
      if (!address) return 'ROOT';
      const title = meta(address)?.title;
      return title ? `${address} · ${title}` : address;
    };
    const canBack = () => index > 0;
    const canFwd = () => index < trail.length - 1;

    /** Called by route() for every Pointer change. */
    function arrive(pointer) {
      const entry = Number.isInteger(history.state?.ztNav) ? history.state.ztNav : null;
      if (entry !== null) {
        step = booted ? Math.sign(entry - index) : 0;
        index = entry;
      } else if (!booted) {
        index = 0;
        trail = [];
        step = 0;
      } else {
        // A new move forgets the places back came from.
        index += 1;
        trail.length = index;
        step = 0;
      }
      booted = true;
      trail[index] = pointer;
      if (entry === null) history.replaceState({ ...(history.state || {}), ztNav: index }, '');
      save();
      render();
    }

    function render() {
      const back = $('#nav-back');
      const fwd = $('#nav-fwd');
      back.disabled = !canBack();
      fwd.disabled = !canFwd();
      back.title = canBack() ? `Back to ${label(trail[index - 1])} (Alt+←) · right-click for more` : 'Back (Alt+←)';
      fwd.title = canFwd() ? `Forward to ${label(trail[index + 1])} (Alt+→) · right-click for more` : 'Forward (Alt+→)';
    }

    const back = () => { if (canBack()) history.back(); };
    const forward = () => { if (canFwd()) history.forward(); };
    const jump = (to) => { if (to !== index && to >= 0 && to < trail.length) history.go(to - index); };

    /** A card that was deleted since: keep stepping the same way, if there is further to go. */
    function skipMissing() {
      if (step < 0 && canBack()) { history.back(); return true; }
      if (step > 0 && canFwd()) { history.forward(); return true; }
      return false;
    }

    /** The cards visited before the current one, latest first, each once. */
    function recent(limit) {
      const seen = new Set([trail[index], state.card?.address]);
      const list = [];
      for (let at = index - 1; at >= 0 && list.length < limit; at -= 1) {
        const address = trail[at];
        const summary = meta(address);
        if (!summary || seen.has(address) || seen.has(summary.address) || missingNodes.has(summary.address)) continue;
        seen.add(summary.address);
        list.push(summary);
      }
      return list;
    }

    /** Right-click (or hold) a button: the places in its direction, as a browser lists them. */
    let menu = null;
    function closeMenu() {
      if (menu) menu.remove();
      menu = null;
    }
    function showMenu(button, direction) {
      closeMenu();
      const rows = [];
      for (let at = index + direction, n = 0; at >= 0 && at < trail.length && n < 12; at += direction, n += 1) {
        const address = trail[at];
        const summary = meta(address);
        rows.push(h('button', { class: 'nav-row', role: 'menuitem', onclick: () => { closeMenu(); jump(at); } },
          h('span', { class: 'addr', text: address || 'ROOT' }),
          h('span', { class: 't' }, address ? titleNodes(summary?.title || (missingNodes.has(address) ? '(deleted)' : address)) : 'all trees')));
      }
      if (!rows.length) return;
      const box = button.getBoundingClientRect();
      menu = h('div', { class: 'nav-menu', role: 'menu', style: `left:${Math.round(box.left)}px;top:${Math.round(box.bottom + 6)}px` },
        h('div', { class: 'nav-menu-head', text: direction < 0 ? 'Back to' : 'Forward to' }), rows);
      document.body.append(menu);
    }

    function install() {
      const wire = (button, direction, act) => {
        let held = null;
        button.addEventListener('click', act);
        button.addEventListener('contextmenu', (event) => { event.preventDefault(); showMenu(button, direction); });
        button.addEventListener('pointerdown', () => { held = setTimeout(() => showMenu(button, direction), 500); });
        for (const name of ['pointerup', 'pointerleave']) button.addEventListener(name, () => clearTimeout(held));
      };
      wire($('#nav-back'), -1, back);
      wire($('#nav-fwd'), 1, forward);
      document.addEventListener('pointerdown', (event) => { if (menu && !menu.contains(event.target)) closeMenu(); }, true);
      document.addEventListener('keydown', (event) => { if (event.key === 'Escape') closeMenu(); });
      window.addEventListener('blur', closeMenu);
    }

    function remember(parsed, { address, title, excerpt, workspace, kind, type, tree }) {
      const summary = { address, title, excerpt, workspace, kind, type, tree };
      const key = parsed.kind === 'place' ? 'place:' + parsed.value : parsed.value;
      lruSet(state.visitedMeta, key, summary, 32);
      save();
      render();
    }

    return { arrive, back, forward, skipMissing, recent, remember, meta, install, get step() { return step; } };
  })();

  // ---------------------------------------------------------------- search
  /**
   * The search tray: a card-catalogue drawer pulled out over the desk. The hits stand in it
   * as slips behind one guide card per tree, the trees in the order of their best hit, a few
   * slips each with the rest folded. The slip you reach for lifts, and its whole card lies
   * beside the drawer; opening it carries that card to the reader. With no words in the
   * field, the drawer holds the cards you visited last.
   */
  const finder = (() => {
    const PER_TREE = 3;
    const TREES = 6;
    const filters = { ws: 'all', type: 'all', mode: 'entry' };
    const previews = new Map();
    let built = false;
    let isOpen = false;
    let data = null;
    let unfolded = new Set();
    // The rows whose folded statements are shown: a fold is a display choice of this tray, never a
    // stored view of the archive.
    const foldedOpen = new Set();
    const clearFolds = () => { unfolded = new Set(); foldedOpen.clear(); };
    let items = [];
    let selected = 0;
    let ticket = 0;
    let previewAbort;
    let closing = null;
    let root, input, count, chips, hits, preview;

    const terms = () => input.value.trim().toLowerCase().split(/\s+/).filter(Boolean);
    const rootOf = (tree) => (/^\d+$/.test(tree) ? tree + '/0' : tree);

    /** Text with every occurrence of the query's words marked. */
    function marked(text, words) {
      if (!text) return [];
      const lower = text.toLowerCase();
      const ranges = [];
      for (const word of words) {
        for (let at = lower.indexOf(word); at >= 0; at = lower.indexOf(word, at + word.length)) ranges.push([at, at + word.length]);
      }
      if (!ranges.length) return [text];
      ranges.sort((a, b) => a[0] - b[0]);
      const nodes = [];
      let from = 0;
      for (const [start, end] of ranges) {
        if (end <= from) continue;
        const begin = Math.max(start, from);
        if (begin > from) nodes.push(text.slice(from, begin));
        nodes.push(h('mark', { text: text.slice(begin, end) }));
        from = end;
      }
      nodes.push(text.slice(from));
      return nodes;
    }

    function build() {
      root = $('#finder');
      input = h('input', { type: 'search', placeholder: 'Search every card: titles, addresses, and text', autocomplete: 'off', spellcheck: 'false', 'aria-label': 'Search cards' });
      count = h('span', { class: 'finder-count' });
      chips = h('div', { class: 'finder-filters' });
      hits = h('div', { class: 'finder-hits', role: 'listbox', 'aria-label': 'Matching cards' });
      preview = h('div', { class: 'finder-preview', 'aria-live': 'polite' });
      root.append(
        h('div', { class: 'finder-scrim', onclick: close }),
        h('section', { class: 'finder-tray', role: 'dialog', 'aria-label': 'Search cards' },
          h('header', { class: 'finder-head' },
            h('span', { class: 'finder-lens', html: '<svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="11" cy="11" r="6.5"/><path d="M16 16l4.5 4.5"/></svg>' }),
            input, count,
            h('button', { class: 'finder-close', title: 'Close (Esc)', onclick: close }, h('kbd', { text: 'Esc' }))),
          chips,
          h('div', { class: 'finder-body' }, hits, preview),
          h('footer', { class: 'finder-keys' },
            h('span', {}, h('kbd', { text: '↑' }), h('kbd', { text: '↓' }), ' choose'),
            h('span', {}, h('kbd', { text: '↵' }), ' open'),
            h('span', {}, h('kbd', { text: '⇧' }), h('kbd', { text: '↵' }), ' to the Table'),
            h('span', {}, h('kbd', { text: 'Esc' }), ' clear · close'))));
      input.addEventListener('input', () => { clearFolds(); search(); });
      input.addEventListener('keydown', onKey);
      root.addEventListener('keydown', (event) => {
        if (event.key === 'Escape' && event.target !== input) { event.preventDefault(); close(); }
      });
      built = true;
    }

    function clearPreview() {
      previewAbort?.abort();
      delete preview.dataset.address;
      preview.replaceChildren();
    }

    function open(text) {
      // Search turned off (`gui_search off`, S28 #121): the tray opens nothing and asks nothing.
      if (!ZtFeatures.allows(state.features, 'search')) return;
      if (!built) build();
      clearTimeout(closing);
      previews.clear();
      clearPreview();
      if (typeof text === 'string') input.value = text;
      isOpen = true;
      root.hidden = false;
      root.classList.remove('closing');
      openRail(false);
      clearFolds();
      search.now();
      input.focus();
      input.select();
    }

    function close() {
      if (!isOpen) return;
      isOpen = false;
      search.cancel();
      clearPreview();
      root.classList.add('closing');
      closing = setTimeout(() => { root.hidden = true; root.classList.remove('closing'); }, reduceMotion() ? 0 : 170);
      if (document.activeElement && root.contains(document.activeElement)) document.activeElement.blur();
    }

    const search = (() => {
      // The moment a word is typed the drawer says it is looking (GUI-15): the old slips dim, the
      // count turns to a spinner, and the cards visited last give way, so no stale slip reads as an answer.
      const pending = () => {
        const words = input.value.trim();
        root.classList.toggle('searching', Boolean(words));
        if (!words) return;
        count.replaceChildren(h('span', { class: 'finder-spin', 'aria-hidden': 'true' }), h('span', { text: 'looking…' }));
        if (!data) {
          items = [];
          clearPreview();
          hits.replaceChildren(h('div', { class: 'finder-empty looking', role: 'status' },
            h('span', { class: 'finder-spin', 'aria-hidden': 'true' }),
            h('p', {}, 'Looking for ', h('q', { text: words }), '…')));
        }
      };
      let controller;
      let timer;
      const cancel = () => {
        ticket++;
        clearTimeout(timer);
        controller?.abort();
        previewAbort?.abort();
      };
      const run = async (mine) => {
        if (mine !== ticket || !isOpen || !ZtFeatures.allows(state.features, 'search')) return;
        const words = input.value.trim();
        if (!words) { data = null; root.classList.remove('searching'); render(); return; }
        controller = new AbortController();
        const { signal } = controller;
        try {
          const answer = await api(`search?q=${enc(words)}&ws=${filters.ws}&type=${filters.type}&mode=${filters.mode}`, undefined, signal);
          if (mine !== ticket || !isOpen || signal.aborted) return;
          data = answer;
          selected = 0;
          root.classList.remove('searching');
          clearPreview();
          render();
        } catch (error) {
          if (mine !== ticket || !isOpen || signal.aborted || error.name === 'AbortError') return;
          root.classList.remove('searching');
          fail(error);
        }
      };
      const go = () => {
        cancel();
        pending();
        const mine = ticket;
        timer = setTimeout(() => run(mine), 110);
      };
      go.now = () => { cancel(); pending(); return run(ticket); };
      go.cancel = cancel;
      return go;
    })();

    function chip(group, value, label, n) {
      const on = filters[group] === value;
      return h('button', {
        class: 'fchip' + (on ? ' on' : '') + (value !== 'all' ? ' ' + value : ''),
        disabled: !on && n === 0,
        'aria-pressed': on ? 'true' : 'false',
        onclick: () => { filters[group] = value; clearFolds(); search.now(); input.focus(); },
      }, h('span', { text: label }), n == null ? null : h('b', { text: String(n) }));
    }

    function renderChips() {
      if (!data) { chips.hidden = true; return; }
      chips.hidden = false;
      const ws = data.workspaces || {};
      const types = data.types || {};
      const sum = (counts) => Object.values(counts).reduce((total, n) => total + n, 0);
      chips.replaceChildren(
        h('div', { class: 'fgroup', role: 'group', 'aria-label': 'Search order' },
          chip('mode', 'entry', 'Entry points'),
          chip('mode', 'plain', 'All matches')),
        h('div', { class: 'fgroup', role: 'group', 'aria-label': 'Workspace' },
          chip('ws', 'all', 'All', sum(ws)),
          chip('ws', 'human', wsLabel('human'), ws.human || 0),
          chip('ws', 'agent', wsLabel('agent'), ws.agent || 0)),
        h('div', { class: 'fgroup', role: 'group', 'aria-label': 'Card type' },
          chip('type', 'all', 'Any type', sum(types)),
          ...Object.keys(CARD_TYPES).map((type) => chip('type', type, CARD_TYPES[type].label, types[type] || 0))),
      );
    }

    /** The role a ranked row names: a register entry point, a hub way in, or an ordinary hit. */
    function roleLabel(hit) {
      if (hit.role === 'entry') return hit.matched_term ? `entry · ${hit.matched_term}` : 'entry';
      if (hit.role === 'member') return 'hub line';
      if (hit.role !== 'hit') return '';
      if (hit.rank_tier === 1) return 'address';
      if (hit.rank_tier === 4) return 'model';
      if (hit.rank_tier === 5) return 'title';
      return '';
    }

    /** A slip: the top of one index card, standing in the drawer. */
    function slip(hit, words) {
      const onTable = spreads.has(hit.address);
      const title = hit.title || '(untitled)';
      const role = hit.role ? roleLabel(hit) : '';
      return h('div', {
        class: 'fslip' + (hit.workspace === 'agent' ? ' agent-ws' : '') + (hit.type && hit.type !== 'idea' ? ' type-' + hit.type : '') + (hit.role ? ' ' + hit.role : '') + (hit.folded ? ' folded' : ''),
        role: 'option', dataset: { address: hit.address },
        onclick: () => choose(hit.address),
        onmousemove: (event) => pointAt(event.currentTarget),
      },
        h('span', { class: 'fslip-head' },
          role ? h('span', { class: 'fslip-role ' + hit.role, text: role }) : null,
          h('span', { class: 'fslip-title' }, title.includes('$') ? titleNodes(title) : marked(title, words)),
          typeStamp(hit.type, null, hit.facet, hit.emphasis, hit.level, hit.form),
          h('span', { class: 'addr', text: hit.address })),
        hit.snippet ? h('span', { class: 'fslip-text' }, hit.snippet.includes('$') ? titleNodes(hit.snippet) : marked(hit.snippet, words)) : null,
        // The row shows the statement it stands for: a matching member whose canonical Card the
        // filters removed still names that Card here (D209, S14-AC05).
        hit.representative && hit.representative !== hit.address
          ? h('button', {
              class: 'fslip-canon', tabindex: '-1', role: 'option',
              dataset: { address: hit.representative },
              title: 'Open the Card that holds this statement',
              onclick: (event) => { event.stopPropagation(); choose(hit.representative); },
              onmousemove: (event) => pointAt(event.currentTarget),
            }, h('span', { text: 'canonical ' }), h('span', { class: 'addr', text: hit.representative }))
          : null,
        hit.members && hit.members.length > 1 ? foldMarker(hit, words) : null,
        hit.reason && (hit.role === 'entry' || hit.role === 'member') ? h('span', { class: 'fslip-why', text: hit.reason }) : null,
        h('button', {
          class: 'fslip-pull' + (onTable ? ' on' : ''), tabindex: '-1',
          title: onTable ? 'On the Table: click to put it back (⇧↵)' : 'Lay it on the Table (⇧↵)',
          onclick: (event) => { event.stopPropagation(); pullHit(hit.address); },
        }, onTable ? '✓' : '+'),
      );
    }

    /**
     * The `+N` one row folds: every Card that states the same confirmed statement, with what each is
     * and whether it matched. A fold hides rows, never Cards: opening a member opens that Card.
     */
    function foldMarker(hit, words) {
      const members = hit.members || [];
      const behind = Math.max(hit.folded || 0, members.length - 1);
      const open = foldedOpen.has(hit.address);
      return h('div', { class: 'fslip-fold' },
        h('button', {
          class: 'ffold fslip-fold-toggle', tabindex: '-1',
          'aria-expanded': open ? 'true' : 'false',
          dataset: { fold: hit.address },
          title: open ? 'Hide the Cards that state the same statement' : 'Show every Card that states the same statement',
          onclick: (event) => { event.stopPropagation(); toggleMembers(hit.address); },
          onmousemove: (event) => pointAt(event.currentTarget),
        }, open ? '− the same statement' : `+${behind} more stating the same statement`),
        open ? h('div', { class: 'fslip-members' },
          members.map((member) => memberLine(member, hit, words))) : null);
    }

    /** One member of a folded row: its address, its title, and what it is in the statement. */
    function memberLine(member, hit, words) {
      const tags = [member.canonical ? 'statement' : (member.statement === 'entry' ? 'entry' : 'same statement')];
      if (member.matched) tags.push(member.kept ? 'matched' : 'filtered out');
      if (member.address === hit.address) tags.push('this row');
      const title = member.title || '(untitled)';
      return h('div', {
        class: 'fslip-member' + (member.canonical ? ' canonical' : '') + (member.address === hit.address ? ' here' : ''),
        role: 'option', dataset: { address: member.address },
        onclick: (event) => { event.stopPropagation(); choose(member.address); },
        onmousemove: (event) => pointAt(event.currentTarget),
      },
        h('span', { class: 'addr', text: member.address }),
        h('span', { class: 'fslip-member-title' }, title.includes('$') ? titleNodes(title) : marked(title, words)),
        h('span', { class: 'fslip-member-tags', text: tags.join(' · ') }));
    }

    /** Show or hide the Cards behind one folded row, without asking the server again. */
    function toggleMembers(at) {
      const keep = selected;
      if (foldedOpen.has(at)) foldedOpen.delete(at);
      else foldedOpen.add(at);
      render();
      select(Math.min(keep, items.length - 1));
      input.focus();
    }

    /** A guide card: the tree the slips behind it belong to. */
    function guide(tree, title, n, kind) {
      return h('header', { class: 'guide-card ' + kind },
        h('span', { class: 'addr', text: rootOf(tree) }),
        h('span', { class: 't' }, titleNodes(title || '(untitled)')),
        n == null ? null : h('span', { class: 'n', text: String(n) }));
    }

    function render() {
      renderChips();
      const words = terms();
      const nodes = [];
      if (!data) {
        count.textContent = '';
        const recent = nav.recent(8).map((node) => ({ ...node, snippet: node.excerpt }));
        if (recent.length) {
          nodes.push(h('section', { class: 'drawer-run recent' },
            h('header', { class: 'guide-card recent' }, h('span', { class: 't', text: 'Visited last' }), h('span', { class: 'n', text: 'Alt+← steps back' })),
            recent.map((hit) => slip(hit, []))));
        } else {
          nodes.push(h('div', { class: 'finder-empty' },
            h('p', { class: 'big', text: 'Look for a card by any words in it.' }),
            h('p', { text: 'Every word must appear in the title, the address, or the text. Titles count most.' })));
        }
      } else if (!data.results.length) {
        count.textContent = 'no cards';
        if (data.mode === 'entry' && data.register_missing) {
          nodes.push(h('p', { class: 'finder-note', text: 'No concept register in this archive: there are no entry points to rank.' }));
        }
        nodes.push(h('div', { class: 'finder-empty' },
          h('p', { class: 'big' }, 'No card holds ', h('q', { text: input.value.trim() }), '.'),
          h('p', { text: words.length > 1 ? 'Every word must appear; try fewer words.' : (filters.ws !== 'all' || filters.type !== 'all' ? 'A filter is on; try All.' : 'Try another spelling or a shorter word.') })));
      } else if (data.mode === 'entry') {
        // Ways in first: one ranked list with roles, never regrouped by tree (D210). Rows and Cards
        // are counted apart, because one row can stand for several Cards that state one statement.
        const shown = data.results.length;
        const rows = data.row_total == null ? data.total : data.row_total;
        const cards = data.total;
        const folded = data.folded_total || 0;
        count.textContent = rows > shown
          ? `best ${shown} of ${rows} rows · ${cards} cards`
          : (folded > 0 ? `${rows} rows · ${cards} cards` : `${cards} card${cards === 1 ? '' : 's'}`);
        if (data.register_missing) {
          nodes.push(h('p', { class: 'finder-note', text: 'No concept register in this archive: these are the ordinary matches, by Card title and text.' }));
        } else if ((data.register_faults || []).length) {
          const faults = data.register_faults.length;
          nodes.push(h('p', { class: 'finder-note', text: `The register has ${faults} fault${faults === 1 ? '' : 's'}; the rows they mark are left out of the entry points.` }));
        }
        nodes.push(h('section', { class: 'drawer-run ranked' }, data.results.map((hit) => slip(hit, words))));
        if (folded > 0) {
          nodes.push(h('p', { class: 'finder-note', text: `${folded} more card${folded === 1 ? '' : 's'} state a statement that a row here already holds; open the row's + to reach ${folded === 1 ? 'it' : 'them'}.` }));
        }
        if (rows > shown) nodes.push(h('p', { class: 'finder-more', text: `${rows - shown} weaker rows are not shown; add a word to narrow the search.` }));
      } else {
        const shown = data.results.length;
        count.textContent = data.total > shown ? `best ${shown} of ${data.total} cards` : `${data.total} card${data.total === 1 ? '' : 's'}`;
        const groups = new Map();
        for (const hit of data.results) {
          if (!groups.has(hit.tree)) groups.set(hit.tree, []);
          groups.get(hit.tree).push(hit);
        }
        const trees = [...groups.entries()];
        const allTrees = unfolded.has('*');
        trees.slice(0, allTrees ? trees.length : TREES).forEach(([tree, list]) => {
          const open = unfolded.has(tree);
          const kept = open ? list : list.slice(0, PER_TREE);
          nodes.push(h('section', { class: 'drawer-run' },
            guide(tree, list[0].tree_title, list.length, /^\d+$/.test(tree) ? 'topic' : 'literature'),
            kept.map((hit) => slip(hit, words)),
            list.length > kept.length ? h('button', {
              class: 'ffold', tabindex: '-1', dataset: { ffold: tree },
              onclick: () => unfold(tree), onmousemove: (event) => pointAt(event.currentTarget),
            }, `+${list.length - kept.length} more in this tree`) : null));
        });
        if (!allTrees && trees.length > TREES) {
          const rest = trees.slice(TREES);
          nodes.push(h('button', {
            class: 'ffold trees', tabindex: '-1', dataset: { ffold: '*' },
            onclick: () => unfold('*'), onmousemove: (event) => pointAt(event.currentTarget),
          }, `+${rest.length} more trees · ${rest.reduce((total, [, list]) => total + list.length, 0)} cards`));
        }
        if (data.total > shown) nodes.push(h('p', { class: 'finder-more', text: `${data.total - shown} weaker matches are not shown; add a word to narrow the search.` }));
      }
      hits.replaceChildren(...nodes);
      items = [...hits.querySelectorAll('.fslip, .ffold, .fslip-member, .fslip-canon')];
      select(Math.min(selected, items.length - 1), { scroll: false });
      if (!items.length) clearPreview();
    }

    function unfold(tree) {
      const at = selected;
      unfolded.add(tree);
      render();
      select(at);
      input.focus();
    }

    function pointAt(item) {
      const at = items.indexOf(item);
      if (at >= 0 && at !== selected) select(at, { scroll: false });
    }

    function select(at, { scroll = true } = {}) {
      selected = Math.max(0, at);
      items.forEach((item, index) => {
        item.classList.toggle('on', index === selected);
        item.setAttribute('aria-selected', index === selected ? 'true' : 'false');
      });
      const item = items[selected];
      if (!item) return;
      if (scroll) item.scrollIntoView({ block: 'nearest' });
      if (item.dataset.address) showPreview(item.dataset.address);
      else clearPreview();
    }

    const showPreview = (() => {
      /** The card's face; until its body arrives, the hit's own words stand in for it. */
      const draw = (card, partial, filled) => {
        const md = h('div', { class: 'md' });
        if (partial) md.append(h('p', { class: 'pending', text: card.snippet || card.excerpt || '' }));
        else if (card.body.trim()) md.innerHTML = card.html;
        else md.append(h('p', { class: 'empty', text: 'No body yet.' }));
        const kindLabel = { topic: 'Topic', literature: 'Literature', regular: 'Card' }[card.kind] || 'Card';
        const face = h('article', { class: 'card in-hand ' + card.kind + (partial ? ' partial' : '') + (filled ? ' filled' : '') + (card.workspace === 'agent' ? ' agent-ws' : '') + (card.type && card.type !== 'idea' ? ' type-' + card.type + hubClass(card) : ''), dataset: { address: card.address } },
          h('header', { class: 'card-head' },
            h('div', { class: 'card-meta' },
              h('span', { class: 'kind-tag ' + card.kind, text: kindLabel }),
              h('span', { class: 'ws-tag ' + card.workspace, text: wsLabel(card.workspace) }),
              typeStamp(card.type, null, card.facet, card.emphasis, card.level, card.form),
              placeStamps(card.address, ({ list }) =>
                applyCardAppearance(head, cardAppearance(card, { station: list.find((place) => place.home) })))),
            h('h1', { class: 'title' }, titleNodes(card.title || '(untitled)'))),
          md);
        const head = $('.card-head', face);
        applyCardAppearance(head, cardAppearance(card));
        if (!partial) wireMarkdown(md, readOnlyMarkdown(card));
        const onTable = spreads.has(card.address);
        preview.replaceChildren(face, h('div', { class: 'preview-actions' },
          h('button', { class: 'btn primary', onclick: () => choose(card.address) }, 'Open', h('kbd', { text: '↵' })),
          h('button', { class: 'btn', onclick: () => pullHit(card.address) }, onTable ? 'On the Table ✓' : 'To the Table', h('kbd', { text: '⇧↵' })),
          card.tree !== card.address && rootOf(card.tree) !== card.address
            ? h('span', { class: 'in-tree' }, 'in ', h('span', { class: 'addr', text: rootOf(card.tree) }), ' ', titleNodes(state.byAddress.get(rootOf(card.tree))?.title || '')) : null));
      };
      const load = debounce(async (address, signal) => {
        if (signal.aborted || !isOpen || preview.dataset.address !== address) return;
        const revision = state.revision;
        const fingerprint = state.fingerprint;
        try {
          const card = await api('card?at=' + enc(address), undefined, signal);
          if (signal.aborted || revision !== state.revision || fingerprint !== state.fingerprint
            || !sameRevision(card, revision) || staleAppearance(card.archive_revision)) return;
          rememberCardAppearance(card);
          previews.set(address, card);
          if (preview.dataset.address === address && isOpen) draw(card, false, true);
        } catch (error) {
          if (!signal.aborted && error.name !== 'AbortError' && revision === state.revision && fingerprint === state.fingerprint
            && preview.dataset.address === address && isOpen && missingCardRead(error)) clearPreview();
          /* non-missing or stale errors keep the current preview */
        }
      }, 70);
      return (address, { redraw, reload } = {}) => {
        if (!isOpen || root.classList.contains('searching')) return;
        if (!reload && preview.dataset.address === address && preview.firstChild && !redraw && !previewAbort?.signal.aborted) return;
        previewAbort?.abort();
        previewAbort = new AbortController();
        const { signal } = previewAbort;
        if (reload) { load(address, signal); return; }
        preview.dataset.address = address;
        const card = previews.get(address);
        if (card && sameRevision(card, state.revision)) {
          draw(card);
          return;
        }
        const hit = data?.results.find((item) => item.address === address) || nav.meta(address);
        if (hit) draw(hit, true);
        load(address, signal);
      };
    })();

    function refreshPreview() {
      previews.clear();
      if (!built) return;
      if (!isOpen) {
        delete preview.dataset.address;
        return;
      }
      const address = preview.dataset.address;
      if (address) showPreview(address, { reload: true });
    }

    function pullHit(address) {
      toggleTable(address);
      const on = spreads.has(address);
      for (const pull of hits.querySelectorAll(`.fslip[data-address="${CSS.escape(address)}"] .fslip-pull`)) {
        pull.classList.toggle('on', on);
        pull.textContent = on ? '✓' : '+';
      }
      if (preview.dataset.address === address) showPreview(address, { redraw: true });
    }

    /**
     * Open a card: the drawer slides away and the card in the hand travels to the reader,
     * where the same card lands, so the eye follows one object.
     */
    function choose(address) {
      const face = preview.querySelector(`.card[data-address="${CSS.escape(address)}"]`);
      const from = face?.getBoundingClientRect();
      const reader = $('#reader').getBoundingClientRect();
      const fly = from && from.width && reader.width > 200 && !reduceMotion();
      close();
      if (fly) {
        const ghost = face.cloneNode(true);
        ghost.classList.add('in-flight');
        Object.assign(ghost.style, { left: from.left + 'px', top: from.top + 'px', width: from.width + 'px', height: from.height + 'px' });
        document.body.append(ghost);
        const scale = Math.min(1.25, (reader.width - 52) / from.width);
        const dx = reader.left + 26 - from.left;
        const dy = reader.top + 28 - from.top;
        state.landing = true;
        ghost.animate([
          { transform: 'translate(0, 0) scale(1) rotate(0deg)', opacity: 1 },
          { transform: `translate(${dx * 0.55}px, ${dy * 0.55 - 18}px) scale(${(1 + scale) / 2}) rotate(-.6deg)`, opacity: 1, offset: 0.55 },
          { transform: `translate(${dx}px, ${dy}px) scale(${scale}) rotate(0deg)`, opacity: 1, offset: 0.86 },
          { transform: `translate(${dx}px, ${dy}px) scale(${scale})`, opacity: 0 },
        ], { duration: 460, easing: 'cubic-bezier(.3, .7, .3, 1)' }).finished.finally(() => ghost.remove());
      }
      go(address);
    }

    function onKey(event) {
      if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
        event.preventDefault();
        if (items.length) select((selected + (event.key === 'ArrowDown' ? 1 : items.length - 1)) % items.length);
      } else if (event.key === 'Enter') {
        event.preventDefault();
        const item = items[selected];
        if (!item) return;
        if (item.dataset.ffold) unfold(item.dataset.ffold);
        else if (item.dataset.fold) toggleMembers(item.dataset.fold);
        else if (event.shiftKey) pullHit(item.dataset.address);
        else choose(item.dataset.address);
      } else if (event.key === 'Escape') {
        event.preventDefault();
        if (input.value) { input.value = ''; clearFolds(); search.now(); } else close();
      }
    }

    /** The Cards the last search found, folded members too (the model network marks their blocks). */
    const foundCards = () => new Set(((data && data.results) || []).flatMap((hit) => [hit.address, ...(hit.members || []).map((m) => m.address)]));
    return { open, close, refreshPreview, hits: foundCards, get isOpen() { return isOpen; } };
  })();

  // ------------------------------------------------------------------- rail
  /** 83300 → 83.3k: a count that keeps a narrow tab readable; the exact figure is in its tooltip. */
  const compactCount = (n) => (n >= 10000 ? new Intl.NumberFormat('en', { notation: 'compact', maximumFractionDigits: 1 }).format(n).toLowerCase() : String(n));

  function renderWorkspaceSwitch() {
    const summaries = state.overview.workspaces || [];
    $('#workspace-switch').replaceChildren(...Object.keys(WORKSPACES).map((id) => {
      const summary = summaries.find((item) => item.id === id) || { topic_trees: 0, literature_trees: 0, cards: 0 };
      return h('button', {
        class: 'ws-tab ' + id + (state.workspace === id ? ' on' : ''),
        role: 'tab',
        'aria-selected': state.workspace === id ? 'true' : 'false',
        title: `${wsLabel(id)} workspace — ${WORKSPACES[id].mcp}`,
        onclick: () => setWorkspace(id, { toRoot: true }),
      },
        h('span', { class: 'ws-dot' }),
        h('span', { class: 'ws-name', text: wsLabel(id) }),
        h('span', { class: 'ws-count', text: compactCount(summary.cards), title: `${(summary.cards ?? 0).toLocaleString()} cards` }),
      );
    }));
    $('#workspace-note').textContent = state.workspace === 'agent'
      ? 'Trees AI agents write over MCP. Links may cross workspaces; cards never move between them.'
      : 'Your own trees. AI agents can read them over MCP but never change them.';
  }

  let lastRailKey, lastRailInputs;
  let activeDrawer;
  function renderRail() {
    const locks = effectiveLocks();
    const host = state.conn?.tree ?? state.tree;
    const activeRoot = state.conn?.tree.tree ?? host?.root ?? state.overviewTreesById.get(host?.tree)?.root ?? host?.tree;
    const family = parentTreeContext();
    const parentRoot = family?.isAttached ? family.root : null;
    const markActive = () => {
      const nested = family?.isAttached ? $('[data-subtree="' + CSS.escape(host.tree) + '"]') : null;
      const drawer = nested ?? (activeRoot != null ? $('[data-shelved="drawer:' + CSS.escape(activeRoot) + '"]') : null);
      const parent = nested && parentRoot != null ? $('[data-shelved="drawer:' + CSS.escape(parentRoot) + '"]') : null;
      if (parent !== activeParentDrawer) {
        activeParentDrawer?.classList.remove('holds');
        parent?.classList.add('holds');
        activeParentDrawer = parent;
      }
      if (drawer !== activeDrawer) {
        activeDrawer?.classList.remove('on');
        drawer?.classList.add('on');
        activeDrawer = drawer;
        if (drawer) keepInRail(drawer);
      }
    };
    // The overview-backed Lock wrapper is recreated by effectiveLocks().
    const filter = ($('#literature-filter')?.value || '').trim().toLowerCase();
    const inputs = [state.workspace, state.overview, state.locks ?? locks.locks, locks.integrity,
      state.connListing, filter, closedShelvesKey(), deletedTrees.size];
    syncConnectionDrawers();
    if (lastRailInputs && inputs.every((value, i) => value === lastRailInputs[i])) {
      markActive();
      return;
    }
    lastRailInputs = inputs;
    const trees = state.overview.trees.filter((tree) => (tree.workspace || 'human') === state.workspace);
    const counts = subtreeCounts();
    const treesSig = JSON.stringify([state.overview.workspaces, trees.map((tree) =>
      [tree.tree, tree.root, tree.kind, tree.title, tree.excerpt, tree.count, tree.locked, tree.literature_type,
        tree.literature_types, counts.get(tree.tree_id), tree.hue, tree.can_style_tree])]);
    const locksSig = JSON.stringify([locks.locks.filter((lock) => !lock.unlocked_at)
      .map((lock) => [lock.root, lock.lock_id, lock.seal, lock.seal_intact]), locks.integrity]);
    const subtreesSig = JSON.stringify(connectionTrees().filter((tree) => tree.attached_tree_id != null)
      .map((tree) => [tree, connectionTooltip(tree)]));
    const railKey = JSON.stringify([state.workspace, treesSig, locksSig, subtreesSig, filter, closedShelvesKey()]);
    if (railKey === lastRailKey) { markActive(); return; }
    lastRailKey = railKey;
    renderWorkspaceSwitch();
    // A Locked tree keeps its drawer and its place (S03, #126); its count tab says `locked` in words,
    // and a paper strap with its seal holds the drawer shut (S05, #128). Right-click, a long press,
    // Shift+F10 or the menu key opens the tree menu: Open tree, then Lock tree… or the Lock's panel,
    // note and unlock.
    const drawer = (tree) => {
      const lock = tree.locked ? ZtLock.activeLock(locks, tree.root) : null;
      const el = h('button', {
        class: 'drawer ' + tree.kind + (tree.locked ? ' locked' : ''),
        title: (tree.locked
          ? `${tree.title || tree.root} — locked tree${lock ? ` (seal ${ZtLock.sealShort(lock.seal)})` : ''}: readable and linkable; its Cards wait for an unlock`
          : tree.title) + ' · right-click for the tree menu',
        'aria-haspopup': 'menu', dataset: { shelved: 'drawer:' + tree.root },
        onclick: () => { go(tree.root); openRail(false); },
      },
        // Row one: the key and the counts; row two: the title. The excerpt rides in the tooltip.
        h('span', { class: 'addr', text: tree.root }),
        h('span', { class: 'drawer-counts' },
          subtreeCountPill(counts.get(tree.tree_id), true),
          h('span', { class: 'n', text: tree.locked ? `${(tree.count ?? 0).toLocaleString()} · locked` : (tree.count ?? 0).toLocaleString() })),
        h('span', { class: 't', text: tree.title || '(untitled)' }),
        lockBand('drawer', tree, lock),
      );
      if (tree.excerpt) el.title += `\n\n${tree.excerpt}`;
      decorateTreeSurface(el, tree, $('.addr', el));
      return treeMenu.wire(el, tree);
    };
    const matches = (tree) => !filter || `${tree.root} ${tree.title || ''} ${tree.excerpt || ''}`.toLowerCase().includes(filter);
    const fill = (id, kind, hint) => {
      const list = trees.filter((tree) => tree.kind === kind);
      $(id).replaceChildren(...(list.length ? list.flatMap((tree) => [drawer(tree), ...subdrawers(tree)]) : [h('div', { class: 'empty-hint', text: hint })]));
    };
    fill('#topic-drawers', 'topic', state.workspace === 'agent' ? 'No agent Topics yet.' : 'No Topics yet — press t.');
    // Literature stands on its type's shelf: a name over the drawers, in one fixed order. A shelf
    // folds shut under its name; the filter opens every shelf and keeps the books that match.
    const shelved = ZtLayout.shelves(trees.filter((tree) => tree.kind === 'literature'));
    const closed = closedShelves();
    const holding = parentRoot ?? activeRoot;
    $('#literature-drawers').replaceChildren(...(shelved.length
      ? shelved.flatMap((shelf) => {
        const shown = shelf.trees.filter(matches);
        if (filter && !shown.length) return [];
        const shut = !filter && closed.has(shelf.id);
        return [shelfHead(shelf, shut, shelf.trees.some((tree) => tree.root === holding), filter ? shown.length : null),
          ...(shut ? [] : shown.flatMap((tree) => [drawer(tree), ...subdrawers(tree)]))];
      })
      : [h('div', { class: 'empty-hint', text: state.workspace === 'agent' ? 'No agent Literature yet.' : 'No Literature yet — press l.' })]));
    if (filter && !$('#literature-drawers').children.length) {
      $('#literature-drawers').append(h('div', { class: 'empty-hint', text: `No book matches “${filter}”.` }));
    }
    $('#archive-root').textContent = state.overview.archive_root;
    markActive();
  }

  const SHELVES_KEY = 'zt-shelves-closed';
  const closedShelves = () => { try { return new Set(JSON.parse(store.get(SHELVES_KEY) || '[]')); } catch { return new Set(); } };
  const closedShelvesKey = () => store.get(SHELVES_KEY) || '';
  let activeParentDrawer;

  /** A shelf's name, which folds its drawers shut or open; a shut shelf that holds the tree on the
   *  stage keeps a dot, so the tree is never lost behind it. */
  const shelfHead = (shelf, shut = false, holds = false, found = null) => h('h3', { class: 'shelf-head' },
    h('button', {
      class: 'shelf-fold' + (shut ? ' shut' : '') + (holds && shut ? ' holds' : ''), type: 'button',
      'aria-expanded': shut ? 'false' : 'true', title: shut ? `Open the ${shelf.label} shelf` : `Fold the ${shelf.label} shelf shut`,
      onclick: () => {
        const set = closedShelves();
        if (set.has(shelf.id)) set.delete(shelf.id); else set.add(shelf.id);
        store.set(SHELVES_KEY, JSON.stringify([...set]));
        renderRail();
      },
    }, h('span', { class: 'caret', 'aria-hidden': 'true', text: '▸' }), h('span', { text: shelf.label }),
    h('span', { class: 'n', text: found == null ? String(shelf.trees.length) : `${found} of ${shelf.trees.length}` })));

  /** Bring a drawer into the rail's own view, without scrolling anything around the rail. */
  function keepInRail(el) {
    const box = el.closest?.('.rail-scroll');
    if (!box?.scrollTo || !el.getBoundingClientRect) return;
    const top = el.getBoundingClientRect().top - box.getBoundingClientRect().top + box.scrollTop;
    const bottom = top + el.offsetHeight;
    if (top < box.scrollTop + 8) box.scrollTo({ top: Math.max(0, top - 48), behavior: reduceMotion() ? 'auto' : 'smooth' });
    else if (bottom > box.scrollTop + box.clientHeight - 8) box.scrollTo({ top: bottom - box.clientHeight + 48, behavior: reduceMotion() ? 'auto' : 'smooth' });
  }

  function openRail(open) {
    $('#app').classList.toggle('rail-open', open ?? !$('#app').classList.contains('rail-open'));
  }

  // ----------------------------------------------------------------- topbar
  function breadcrumbTail(at, parent, root) {
    const chain = at ? [at] : [];
    while (at && at !== root && chain.length < 5) {
      at = parent(at);
      if (at) chain.push(at);
    }
    return chain.length === 5 && at !== root && root
      ? [root, '…', ...chain.slice(0, 3).reverse()] : chain.reverse();
  }

  /** A breadcrumb's label (GUI-15): the tree's root in full, every Card below it by the suffix
   *  after the tree's key, so a deep trail does not repeat one long prefix. */
  function crumbLabel(full, rootFull) {
    if (!full || !rootFull || full === rootFull) return full;
    const key = String(rootFull).split('/')[0];
    return full.startsWith(key + '/') ? full.slice(key.length) : full;
  }
  function renderTopbar() {
    const stats = state.overview?.stats;
    if (stats) $('#stats').textContent = `${stats.total} cards · ${stats.topics} topics · ${stats.literature} literature`;
    const pill = $('#broken-pill');
    pill.hidden = !state.overview?.broken;
    pill.textContent = (state.overview?.broken || 0) + ' broken';
    const brokenAsOf = state.overview?.broken_as_of;
    pill.title = brokenAsOf == null ? '' : 'Broken links as of content revision ' + brokenAsOf;

    const trail = [
      h('button', {
        class: 'ws-tag ' + state.workspace, title: 'Switch workspace (w)',
        text: wsLabel(state.workspace),
        onclick: () => setWorkspace(state.workspace === 'agent' ? 'human' : 'agent', { toRoot: true }),
      }),
      h('a', { href: '#/', text: 'ROOT' }),
    ];
    if (state.activeCoordId || state.conn?.station) {
      const station = currentCoordinate();
      const byId = state.conn?.byCoordId || state.byCoordId;
      const root = byId.get(state.prepared?.rootCoordId ?? state.tree?.root_coord_id);
      const shown = breadcrumbTail(station, (at) => byId.get(coordParent(at)), root);
      const rootCoord = root?.coord || shown.find((at) => at && at !== '…')?.coord;
      const parent = parentTreeContext();
      if (parent?.isAttached) {
        trail.push(h('span', { class: 'sep', text: '›' }));
        trail.push(h('a', { href: '#/card/' + enc(parent.root), text: parent.root,
          title: 'Parent tree ' + parent.key, onclick: (event) => { event.preventDefault(); go(parent.root); } }));
      }
      for (const at of shown) {
        trail.push(h('span', { class: 'sep', text: '›' }));
        if (at === '…') { trail.push(h('span', { class: 'sep', text: '…' })); continue; }
        const label = at === root && parent?.isAttached ? attachedCoordinateLabel(at.coord, parent.host) : crumbLabel(at.coord, rootCoord);
        if (at === station) trail.push(h('span', { class: 'cur', text: label, title: at.coord }));
        else trail.push(h('a', { href: CONN.stationHash(coordId(at)), text: label, title: at.coord }));
      }
    } else if (state.pointer) {
      const shown = breadcrumbTail(state.pointer, (at) => state.prepared?.byAddress.get(at)?.parent ?? parentOf(at),
        state.tree?.root);
      const rootAt = state.tree?.root;
      for (const at of shown) {
        trail.push(h('span', { class: 'sep', text: '›' }));
        if (at === '…') { trail.push(h('span', { class: 'sep', text: '…' })); continue; }
        const label = crumbLabel(at, rootAt);
        if (at === state.pointer) trail.push(h('span', { class: 'cur', text: label, title: at }));
        else trail.push(h('a', { href: '#/card/' + enc(at), text: label, title: at }));
      }
    }
    $('#trail').replaceChildren(...trail);
  }

  // ------------------------------------------------------------------ stage
  const camera = { map: { x: 40, y: 70, k: 1 }, table: { x: 0, y: 0, k: 1 }, constellation: { x: 0, y: 0, k: 1 } };
  const MODES = ['map', 'table', 'constellation'];
  /** The camera of the view that lays Cards on a plane: the Map's or the Table's. */
  const planeCamera = () => (state.mode === 'table' ? camera.table : camera.map);
  const reduceMotion = () => matchMedia('(prefers-reduced-motion: reduce)').matches;
  /** Whether the Map shows a tree now, including a selected Missing Coordinate. */
  const onMap = () => state.mode === 'map' && !!(state.conn ? state.conn.focusCard : state.tree && (state.card || missingCoordinate()));

  // The viewport's size, read once and then kept current by a ResizeObserver (#240), so a render
  // never forces a layout just to learn it. A size of zero (the stage not laid out yet) is read again.
  const viewportSize = (() => {
    const box = { w: 0, h: 0 };
    let watched = false;
    return () => {
      if (!box.w || !box.h) {
        const viewport = $('#viewport');
        box.w = viewport.clientWidth; box.h = viewport.clientHeight;
        if (!watched && typeof ResizeObserver === 'function') {
          watched = true;
          new ResizeObserver(() => {
            const unsized = !box.w || !box.h;
            box.w = viewport.clientWidth; box.h = viewport.clientHeight;
            // A stage first laid out after its first render (a pane still opening) places the
            // camera again; later size changes only draw what came into view.
            if (unsized && box.w && box.h) renderStage();
            else if (onMap()) map.cameraMoved();
          }).observe(viewport);
        }
      }
      return box;
    };
  })();

  function setMode(mode) {
    closeSubtreePicker();
    state.mode = mode;
    store.set('zt-mode', mode);
    for (const button of document.querySelectorAll('.seg [data-mode]')) {
      button.classList.toggle('on', button.dataset.mode === mode);
    }
    renderStage();
  }

  function setExpandAll(on) {
    state.expandAll = on;
    store.set('zt-expand', on ? '1' : '0');
    renderStage();
  }

  /**
   * Show or hide the Term edges in the Map, the Table and the Constellation (S16, #158). One
   * switch for all three views, kept like the other view options in this browser only; it never
   * adds or removes a Card, only the dotted Term edges between them.
   */
  function setCrossEdges(on) {
    state.crossEdges = on;
    store.set('zt-cross-edges', on ? '1' : '0');
    renderStage();
  }

  function setTermEdges(on) {
    state.termEdges = on;
    store.set('zt-term-edges', on ? '1' : '0');
    renderStage();
  }

  /** A Card's edges as the views draw them now: its ordinary Links, and its Term uses when shown. */
  const edgesOf = (address) => ZtLayout.edgeSplit(state.byAddress.get(address), state.termEdges);

  let crossingSourceSignature;
  function renderCrossingSource() {
    const select = $('#cross-source');
    const parent = parentTreeContext();
    const hasCrossings = Object.keys(state.tree?.crossings || {}).length > 0;
    const sources = new Map();
    for (const tree of [...Object.values(state.tree?.crossings || {}), ...attachedSubtrees(parent, { withDeleted: true })]) {
      if (tree.tree_id) sources.set(tree.tree_id, tree);
    }
    // A projection can arrive before the separate Connection listing catches up to it.
    const listing = state.connListing;
    if (listing) {
      for (const id of sources.keys()) {
        if (!state.connectionTreesById.has(id) && !state.overviewTreesById.has(id)
          && (deletedTrees.has(id) || listing.archiveRevision >= state.tree?.archive_revision)) sources.delete(id);
      }
      // A locally deleted source stays selected until a complete read confirms its removal.
      const selected = state.crossSourceTreeId;
      if (selected != null && !sources.has(selected) && !state.connectionTreesById.has(selected)) state.crossSourceTreeId = null;
    }
    for (const id of deletedTrees) if (id !== state.crossSourceTreeId) sources.delete(id);
    const options = Array.from(sources, ([id, tree]) => [id, `${tree.tree} · ${connectionTitle(tree)}`])
      .sort((a, b) => a[1].localeCompare(b[1], undefined, { numeric: true }));
    const signature = JSON.stringify(options);
    if (signature !== crossingSourceSignature) {
      crossingSourceSignature = signature;
      select.replaceChildren(h('option', { value: '', text: 'All crossings' }),
        ...options.map(([id, label]) => h('option', { value: id, text: label })));
    }
    select.value = state.crossSourceTreeId ?? '';
    // The source list appears only with the Crossings switch on and a real choice to make.
    select.hidden = !!state.conn || !onMap() || !state.crossEdges || !hasCrossings || options.length < 2;
  }

  function crossingExits(card, coordinate = card.coordinate) {
    return CONN.exitsAt(state.prepared?.crossIndex ?? state.tree?.crossIndex ?? state.tree?.crossings,
      coordId(coordinate) || card.address);
  }

  function jumpToCrossing(anchor, exit, card) {
    if (actionSubject().kind === 'pending') return;
    const ids = exit.stations || [];
    if (ids.length === 0) { openConnTree(exit.tree); return; }
    if (ids.length === 1) { openStation(ids[0]); return; }
    const stations = state.tree?.crossings?.[exit.tree]?.stations || [];
    const choices = ids.map((id) => state.tree?.crossIndex?.stationsById?.get(id)
      ?? stations.find((station) => coordId(station) === id)).filter(Boolean).map((station) => ({
      label: station.coord, detail: lookupNode(station.address)?.title ?? card.title,
      run: () => openStation(coordId(station)),
    }));
    openSubtreePicker(anchor, `Choose a station in ${exit.tree}`, choices);
  }

  function crossingExitLink(exit, card, mapPill = false) {
    const label = `${exit.tree} · ${exit.n} exit${exit.n === 1 ? '' : 's'}`;
    const open = (event) => { event.stopPropagation(); jumpToCrossing(event.currentTarget, exit, card); };
    const el = h(mapPill ? 'span' : 'button', {
      class: 'cross-exit', text: mapPill ? `${exit.tree} ↗` : label, title: label, 'aria-label': label,
      'aria-haspopup': exit.stations?.length > 1 ? 'dialog' : null,
      type: mapPill ? null : 'button', role: mapPill ? 'button' : null, tabindex: mapPill ? '0' : null,
      onclick: open,
      onkeydown: mapPill ? (event) => { if (event.key === 'Enter' || event.key === ' ') { event.preventDefault(); open(event); } } : null,
    });
    return applyTreeInk(el, { tree_id: exit.tree_id, tree: exit.tree, kind: 'connection' });
  }

  /** Focus | Whole tree: a two-way switch like the view switch, the mode in force lit (GUI-16). */
  function setLensSwitch(hidden) {
    const lens = $('#lens-toggle');
    lens.hidden = hidden;
    lens.dataset.lens = state.expandAll ? 'whole' : 'focus';
    lens.setAttribute('aria-label', state.expandAll ? 'Whole tree is shown: focus on the pointer' : 'Focus is shown: unfold the whole tree');
    lens.title = state.expandAll ? 'Focus on the pointer and fold the rest (x)' : 'Unfold the whole tree (x)';
  }

  function renderStage() {
    if (!state.overview) return;
    const inTree = onMap();
    if (state.mode !== 'map' || !inTree) map.stopMotion();
    spanActive();
    const parent = parentTreeContext();
    renderSubtreeSwitcher(parent);
    markPendingTab();
    renderCrossingSource();
    const connView = !!(state.conn && state.mode === 'map');
    $('#conn-bar').hidden = !!PORTABLE || state.mode !== 'map' || !state.tree;
    if (!PORTABLE && state.mode === 'map' && state.tree && !connView) {
      const catalogTree = state.overviewTreesById.get(state.tree.tree_id ?? state.tree.tree);
      renderMapTreeMenu(catalogTree ?? { ...state.tree, locked: !!ZtLock.activeLock(effectiveLocks(), state.tree.root) });
    }
    if (connView) {
      // The stations are index cards in the same focus lens as a Topic or Literature tree, each on
      // the card stock of the tree it comes from; the tree connections are the focus's Links.
      const conn = state.conn;
      for (const id of ['#desk', '#table-plane', '#term-toggle', '#cross-toggle', '#sky', '#sky-loading', '#table-tools', '#table-empty', '#table-hand', '#ask-bar']) $(id).hidden = true;
      $('#stage-title').hidden = false;
      $('#plane').hidden = false;
      $('.zoom').hidden = false;
      $('#viewport').classList.remove('table-mode');
      $('#app').classList.remove('at-table');
      setLensSwitch(false);
      if (!PORTABLE) renderMapTreeMenu(connMenuTree(state.connectionTreesById.get(conn.tree.tree_id) ?? conn.tree));
      map.render();
      const total = conn.map.cards.length;
      const shown = map.shownCount();
      setStageTitle(`Connection ${conn.tree.tree}${conn.tree.untitled || !conn.tree.title ? '' : ` · ${conn.tree.title}`}`,
        (shown < total ? `${shown.toLocaleString()} of ${total.toLocaleString()} stations in view` : `${total.toLocaleString()} station${total === 1 ? '' : 's'}`)
        + (conn.tree.locked ? ' · locked' : ''));
      return;
    }
    const onTableMode = state.mode === 'table';
    $('#desk').hidden = state.mode !== 'map' || inTree;
    $('#plane').hidden = !inTree;
    $('#table-plane').hidden = !onTableMode;
    // While a question's proposal lies on the Table, the ask bar takes the stage row: the title and
    // the Table's tools stand down so nothing overlaps the tabs or the zoom.
    const previewing = spreads.previewing();
    $('#stage-title').hidden = onTableMode && previewing;
    $('#table-tools').hidden = !onTableMode || previewing;
    const subtreeSpread = $('#subtree-spread');
    subtreeSpread.hidden = !onTableMode || !parent || !!PORTABLE;
    subtreeSpread.disabled = !attachmentReady(parent);
    if (parent) subtreeSpread.title = `Start a subtree of ${parent.key} with the Cards on the Table, or add them to one`;
    $('#viewport').classList.toggle('table-mode', onTableMode);
    $('#app').classList.toggle('at-table', onTableMode);
    if (!onTableMode) { $('#table-empty').hidden = true; $('#table-hand').hidden = true; $('#ask-bar').hidden = true; }
    $('#sky').hidden = state.mode !== 'constellation';
    if (state.mode !== 'constellation') $('#sky-loading').hidden = true;
    $('#sky-label').hidden = true;
    $('.zoom').hidden = state.mode === 'map' && !inTree;
    renderTableCount();
    setLensSwitch(!inTree);
    // The Crossings switch: shown in a Topic or Literature tree that a Connection tree crosses.
    const cross = $('#cross-toggle');
    const crossing = inTree && state.tree && state.tree.crossings ? Object.keys(state.tree.crossings).length : 0;
    cross.hidden = !crossing;
    cross.classList.toggle('on', state.crossEdges);
    cross.setAttribute('aria-pressed', state.crossEdges ? 'true' : 'false');
    cross.querySelector('span').textContent = crossing === 1 ? 'Crossings · 1 tree' : `Crossings · ${crossing} trees`;
    cross.title = state.crossEdges
      ? 'Every Connection tree that crosses this tree is drawn where it lies in this tree: show only the lines of the card you hold again'
      : 'Draw every Connection tree that crosses this tree, where it lies in this tree (the lines of the card you hold are always drawn)';
    const terms = $('#term-toggle');
    terms.hidden = !(inTree || onTableMode || state.mode === 'constellation');
    terms.classList.toggle('on', state.termEdges);
    terms.setAttribute('aria-pressed', state.termEdges ? 'true' : 'false');
    terms.title = state.termEdges
      ? 'Term uses are drawn as dotted pencil lines marked “term”: hide them again'
      : 'Show the Term uses: a dotted pencil line from a Card to the Term it uses (a word, not a reasoning Link)';
    const title = $('#stage-title');
    title.removeAttribute('title');
    if (state.mode === 'constellation') {
      title.textContent = `Constellation · ${state.overview.trees.length} trees · ${state.overview.stats.total} cards`;
      sky.show();
    } else if (onTableMode) {
      hydrateSpreads();
      const count = tableView.render();
      renderAskBar();
      title.textContent = spreads.previewing()
        ? (count ? `Ask · ${count} proposed card${count === 1 ? '' : 's'} on a temporary Table` : 'Ask · nothing justified')
        : (count ? `On the Table · ${count} card${count === 1 ? '' : 's'}` : 'The Table');
    } else if (!inTree) {
      title.textContent = `The cabinet · ${wsLabel(state.workspace)} workspace`;
      renderDesk();
    } else {
      map.render();
      const tree = state.tree;
      const shown = map.shownCount();
      const total = (tree.mapCards || tree.cards).length;
      // GUI-15: the rail counts the Cards filed in the tree; a tree whose map also holds other
      // places of Cards (subtree coordinates) counts those as places, and says both.
      const filed = (tree.cards || []).length;
      const what = total !== filed ? 'place' : 'card';
      const n = (x) => x.toLocaleString();
      setStageTitle(`${tree.kind === 'literature' ? 'Literature' : 'Topic'} ${tree.tree} · ${tree.title}`,
        (shown < total ? `${n(shown)} of ${n(total)} ${what}s in view` : `${n(total)} ${what}${total === 1 ? '' : 's'}`)
        + (total !== filed ? ` · ${n(filed)} card${filed === 1 ? '' : 's'} filed` : ''));
    }
  }

  /** The stage title: the tree's name, which gives way first, and its count, which always shows. */
  function setStageTitle(name, count) {
    const title = $('#stage-title');
    title.replaceChildren(h('span', { class: 'st-name', text: name }), h('span', { class: 'st-count', text: count }));
    title.title = `${name} — ${count}`;
  }

  let deskSignature;
  function renderDesk() {
    const agent = state.workspace === 'agent';
    const trees = state.overview.trees.filter((tree) => (tree.workspace || 'human') === state.workspace);
    const connections = connectionTrees().filter((tree) => tree.workspace === state.workspace);
    const counts = subtreeCounts();
    const signature = JSON.stringify([state.workspace, state.locksPrint, [...trees, ...connections].map((tree) =>
      [tree, counts.get(tree.tree_id), tree.attached_tree_id == null ? null : [connectionTooltip(tree),
        (state.overviewTreesById.get(tree.attached_tree_id) ?? state.connectionTreesById.get(tree.attached_tree_id))?.workspace], treeAppearanceSignature(tree)])]);
    if (signature === deskSignature) return;
    deskSignature = signature;
    const zone = (kind) => trees.filter((tree) => tree.kind === kind);
    const largest = Math.max(1, ...trees.map((tree) => tree.count));
    // A stack shows a stamp for each kind of non-Idea Card it holds, with a tally past one.
    const tally = (type, count) => (count
      ? h('span', { class: 'tally' }, typeStamp(type, `${count} ${CARD_TYPES[type].label} Card${count === 1 ? '' : 's'}`), count > 1 ? `×${count}` : null)
      : null);
    // A bigger tree is a thicker stack: up to four sheets under the face. A Locked tree's stack wears
    // a paper band with its seal across every sheet and the root's face (S05, #128); the band says
    // `locked` and the seal's 12 characters in words. The stack opens the same tree menu as its drawer.
    const stack = (tree) => {
      const el = h('button', {
        class: 'stack ' + tree.kind + (tree.locked ? ' locked' : ''), onclick: () => go(tree.root),
        dataset: { shelved: 'stack:' + tree.root },
        title: `${tree.title}${tree.locked ? ' — locked tree' : ''} · right-click for the tree menu`, 'aria-haspopup': 'menu',
      },
        tree.count > 6 ? h('span', { class: 'sheet s4' }) : null,
        tree.count > 2 ? h('span', { class: 'sheet s3' }) : null,
        tree.count > 1 ? h('span', { class: 'sheet s2' }) : null,
        h('span', { class: 'face' },
          h('span', { class: 'kind', text: `${tree.kind === 'literature' ? 'Literature' : 'Topic'} · ${tree.root}` }),
          h('span', { class: 't', text: tree.title || '(untitled)' }),
          tree.excerpt ? h('span', { class: 'x' }, titleNodes(tree.excerpt)) : null,
          h('span', { class: 'foot' },
            h('span', { class: 'types' },
              h('span', { class: 'count', text: (tree.count ?? 0).toLocaleString(), title: `${(tree.count ?? 0).toLocaleString()} card${tree.count === 1 ? '' : 's'} filed in this tree` }),
              subtreeCountPill(counts.get(tree.tree_id), true),
              tally('event', tree.events),
              tally('finding', tree.findings),
              tally('model', tree.models),
              tally('term', tree.terms),
            ),
            h('span', { class: 'gauge', title: `${tree.count} of the ${largest} cards in the largest tree` },
              h('i', { style: `width: ${Math.max(6, Math.round(100 * tree.count / largest))}%` })),
          ),
        ),
        lockBand('desk', tree, tree.locked ? ZtLock.activeLock(effectiveLocks(), tree.root) : null),
      );
      decorateTreeSurface(el, tree, $('.kind', el));
      return treeMenu.wire(el, tree);
    };
    const groupedStack = (tree) => stackWithSubdrawers(tree, stack(tree));
    const newStack = (label, key, action) => h('button', { class: 'stack new', onclick: action },
      h('span', { class: 'face' }, h('span', { class: 'plus', text: '+' }), h('span', { text: label }), h('kbd', { text: key })));
    const zoneHead = (kind, label) => h('h2', { class: 'zone-head ' + kind }, h('span', { text: label }), h('span', { class: 'n', text: String(zone(kind).length) }));
    const zoneSection = (kind, label, newLabel, key, action) => [
      zoneHead(kind, label),
      h('div', { class: 'desk-grid' }, zone(kind).map(groupedStack), newStack(newLabel, key, action)),
    ];
    // Each Literature type is a shelf of stacks. A new Literature Card starts in Others, so its
    // blank stack stands on that shelf, which is always drawn.
    const literatureShelves = () => ZtLayout.shelves(zone('literature'), 'others').map((shelf) => h('section', { class: 'shelf' },
      shelfHead(shelf),
      h('div', { class: 'desk-grid' }, shelf.trees.map(groupedStack),
        shelf.id === 'others' ? newStack('New Literature', 'l', () => newLiterature()) : null),
    ));
    $('#desk').replaceChildren(
      h('div', { class: 'desk-intro' },
        h('span', { class: 'ws-tag ' + state.workspace, text: `${wsLabel(state.workspace)} workspace` }),
        h('h1', { text: agent
          ? (trees.length ? 'The agent’s slip-box' : 'The agent’s slip-box is empty')
          : (trees.length ? 'Your slip-box' : 'An empty slip-box') }),
        h('p', { text: agent
          ? 'AI agents grow these trees through the zt MCP server. Their cards may link to yours; yours stay read-only to them.'
          : (trees.length
            ? 'Every Topic and Literature Card roots its own tree. Open a stack to walk its cards.'
            : 'Start a Topic for your own ideas, or a Literature Card for a work you are reading.') }),
      ),
      ...zoneSection('topic', 'Topic zone', 'New Topic', 't', () => newCard('topic', '')),
      zoneHead('literature', 'Literature zone'),
      ...literatureShelves(),
      ...connectionZone(),
    );
  }

  function stackWithSubdrawers(tree, stack) {
    const children = subdrawers(tree);
    return children.length ? h('div', { class: 'stack-group' }, stack, children) : stack;
  }

  /** The desk's Connection zone: one stack per Connection tree of this Workspace, the same stack
   *  and tree menu as a Topic or Literature tree, most recent first. */
  function connectionZone() {
    const counts = subtreeCounts();
    const trees = flatConnectionTrees(state.workspace).sort((a, b) => String(b.created_at || '').localeCompare(String(a.created_at || '')));
    const stack = (t) => {
      const count = t.total_coordinates ?? ((t.mounted || 0) + (t.native || 0));
      const el = h('button', {
        class: 'stack connection' + (t.locked ? ' locked' : ''), onclick: () => openConnTree(t.tree),
        title: connectionTooltip(t), 'aria-haspopup': 'menu',
      },
        count > 6 ? h('span', { class: 'sheet s4' }) : null,
        count > 2 ? h('span', { class: 'sheet s3' }) : null,
        count > 1 ? h('span', { class: 'sheet s2' }) : null,
        h('span', { class: 'face' },
          h('span', { class: 'kind', text: `Connection · ${t.tree}` }),
          h('span', { class: 't' + (connectionTitle(t) === '(untitled)' ? ' untitled' : ''), text: connectionTitle(t) }),
          h('span', { class: 'x', text: (t.purpose ? `${t.purpose} · ` : '') + (t.counts || '') }),
          h('span', { class: 'foot' }, h('span', { class: 'types' },
            h('span', { class: 'count', text: `${count} station${count === 1 ? '' : 's'}` }),
            subtreeCountPill(counts.get(t.tree_id), true))),
        ),
      );
      const tree = connMenuTree(t);
      decorateTreeSurface(el, tree, $('.kind', el));
      return treeMenu.wire(el, tree);
    };
    const blank = h('button', { class: 'stack new', onclick: () => newConnectionTree().catch(fail) },
      h('span', { class: 'face' }, h('span', { class: 'plus', text: '+' }), h('span', { text: 'New Connection tree' }), h('kbd', { text: 'c' })));
    return [
      h('h2', { class: 'zone-head connection' }, h('span', { text: 'Connection zone' }), h('span', { class: 'n', text: String(trees.length) })),
      h('div', { class: 'desk-grid' }, trees.map((tree) => stackWithSubdrawers(tree, stack(tree))), PORTABLE ? null : blank),
    ];
  }

  // -------------------------------------------------------------------- map
  // The Map is a focus lens over the current tree (see layout.js). The Pointer card is
  // pulled out of the drawer; its path, parent, children, and run neighbours stand up as
  // cards; the rest of what is shown lies as slips; everything else is folded into "+N"
  // counts. Only the Pointer's Links are drawn. Each move of the Pointer re-runs the
  // layout and glides the cards to their new places.
  const map = (() => {
    const els = new Map();   // Coordinate ID -> node element, only for nodes the camera sees (#241)
    const paths = new Map(); // edge key -> SVG path
    let edgePlan = [];
    const pendingNodes = new Set();
    const legacyIncidentEdges = new WeakMap();
    let drawn = new Map();   // address -> geometry of every node of the lens, as on screen now
    let view = null;
    let hovered = null;
    let frame = 0;
    let gliding = false;
    let culling = 0;         // a pending cull pass: at most one per animation frame
    let marks = 0;           // the one timer that settles a render's entering and leaving marks
    let leaving = [];
    // The riffled bundles (#239): list parent -> anchor index. A move of the Pointer anchors
    // every list on its path again, so the riffles are forgotten.
    let windows = {};
    let windowsFor = null;
    let partStarts = new Map();
    const cam = camera.map;
    const keyOf = (path) => state.tree?.byCoord?.get(path) || path;
    const pathOf = (key) => state.byCoordId.get(key)?.coord || key;

    // The stage header is docked above the viewport, so the map only keeps a small margin under it.
    const stageTop = () => 20;
    const GLIDE_LIMIT = 150; // more moving cards than this snap (#240)
    const lerp = (a, b, t) => a + (b - a) * t;
    // Half a screen of margin around the view is drawn too, so a pan never shows a hole.
    const margin = (rect) => Math.max(rect.w, rect.h) / 2;

    /** Write a node's class only when it changed (#240), keeping its transient marks. */
    function setClass(el, base) {
      if (el.ztBase === base) return;
      const keep = ['entering', 'leaving', 'in-span', 'pending-target'].filter((mark) => el.classList.contains(mark));
      el.className = keep.length ? base + ' ' + keep.join(' ') : base;
      el.ztBase = base;
    }

    function syncPending(el) {
      const target = state.navigation?.pending ? state.navigation.pendingTarget : null;
      const { address, coordId } = el.dataset;
      const pending = Boolean(target && (target.startsWith('place:') ? coordId && 'place:' + coordId === target : address === target));
      el.classList.toggle('pending-target', pending);
      return pending;
    }

    function trackPending(el) {
      if (syncPending(el)) pendingNodes.add(el);
      else pendingNodes.delete(el);
    }

    function content(el, card, n, outline) {
      if (card.station) { stationContent(el, card, n); return; }
      el.ztCardId = card?.card_id ?? card?.coordinate?.card_id ?? card?.station?.cardId ?? null;
      const occurrence = card.coordinate;
      const home = card.homeAddress || card.address;
      const appearance = cardAppearance(card, { host: state.tree });
      const linkedIn = state.linkedIn?.has(n.address);
      const linkedOut = state.linkedOut?.has(n.address);
      setClass(el, ['node', n.lod, 'role-' + n.role,
        appearance.missing ? 'missing' : '',
        card.edge === 'root' ? 'root ' + card.kind : '',
        card.type && card.type !== 'idea' ? 'type-' + card.type + hubClass(card) : '',
        card.facet ? 'model-part' : '',
        n.folded ? 'folded' : '',
        linkedIn ? 'in' : '',
        linkedOut ? 'out' : '',
        spreads.has(home) ? 'on-table' : '',
      ].filter(Boolean).join(' '));
      const external = card.links.filter((target) => !outline.card.has(target)).length;
      // Every coordinate of the Card on its top row; @N only for places the page could not draw.
      const places = appearance.missing ? { list: [{ coord: card.address, tree: state.tree.tree, current: true, status: 'missing' }] }
        : placesOf(home, { id: coordId(occurrence), coord: card.address, tree: state.tree.tree }, appearance);
      const others = Math.max(0, (occurrence?.places ?? places.list.length) - places.list.length);
      const exits = n.lod === 'focus' && !appearance.missing ? crossingExits(card) : [];
      const signature = [n.lod, n.folded, el.ztCardId, card.address, card.title, card.type, card.facet, card.emphasis, card.level, card.form, card.inbound, external, card.excerpt, appearance.missing, occurrence?.repeatCount, occurrence?.gloss, others, placesKey(places, false), JSON.stringify(exits)].join('\u0001');
      if (el.dataset.sig === signature) {
        if (el.dataset.appliedAppearanceSig !== appearanceSignature(appearance)) applyCardAppearance(el, appearance);
        return;
      }
      el.dataset.sig = signature;
      el.title = card.title + (card.excerpt ? '\n\n' + card.excerpt : '');
      const fold = n.folded ? h('span', {
        class: 'badge fold', title: `${n.folded} more card${n.folded === 1 ? '' : 's'} filed behind — open this card to unfold them`,
        text: '+' + n.folded.toLocaleString(),
      }) : null;
      const title = h('span', { class: 't' + (card.title ? '' : ' untitled') }, card.title ? titleNodes(card.title) : 'untitled');
      const gone = appearance.missing ? h('span', { class: 'badge missing', text: 'missing' }) : null;
      const gloss = appearance.missing && occurrence?.gloss ? h('span', { class: 'gloss', text: occurrence.gloss }) : null;
      const type = appearance.missing ? null : typeStamp(card.type, null, card.facet, card.emphasis, card.level, card.form);
      const repeat = repeatBadge(occurrence?.repeatCount);
      if (n.lod === 'slip') {
        el.replaceChildren(...[placeTop(places, n.lod), title, gone, gloss, repeat, morePlaces(card.address, others, coordId(occurrence)), slipType(type), fold].filter(Boolean));
        applyCardAppearance(el, appearance, true);
        return;
      }
      el.replaceChildren(...[
        h('span', { class: 'top' },
          placeTop(places, n.lod),
          h('span', { class: 'badges' },
            gone, repeat, morePlaces(card.address, others, coordId(occurrence)), type,
            card.inbound ? h('span', { class: 'badge in', title: `Referred by ${card.inbound}`, text: '←' + card.inbound }) : null,
            external ? h('span', { class: 'badge', title: 'Links to other trees', text: '↗' + external }) : null,
            fold,
            exits.map((exit) => crossingExitLink(exit, card, true)),
          ),
        ),
        title,
        gloss,
        n.lod === 'focus' && card.excerpt ? h('span', { class: 'x' }, titleNodes(card.excerpt)) : null,
      ].filter(Boolean));
      applyCardAppearance(el, appearance, true);
    }

    /** A slip's type stamp, cut to a short mark (Thm, Def, Model …) so the title keeps the slip's
     *  width (GUI-03); the full name stays in its tooltip. */
    const SHORT_TYPE = {
      theorem: 'Thm', definition: 'Def', corollary: 'Cor', lemma: 'Lem', proposition: 'Prop', axiom: 'Ax',
      theory: 'Thy', model: 'Model', event: 'Event', finding: 'Find', hub: 'Hub', term: 'Term', cited: 'Cited',
    };
    function slipType(stamp) {
      if (!stamp) return null;
      const cls = [...stamp.classList];
      const form = cls.find((c) => c.startsWith('form-'))?.slice(5);
      const kind = cls.find((c) => SHORT_TYPE[c]);
      const part = cls.includes('part');
      const text = part ? stamp.textContent.split(' · ').pop() : SHORT_TYPE[form] || SHORT_TYPE[kind] || stamp.textContent.split(' · ')[0];
      stamp.classList.add('short');
      stamp.title = stamp.title || stamp.textContent;
      stamp.textContent = text;
      return stamp;
    }

    /**
     * A Map card's top row: every coordinate of its Card, home first, then the place drawn here,
     * then the rest. The lifted card stamps them (press to copy, ↗ to open); every other card
     * writes them small. Coordinates of the parent tree and its subtrees omit the shared tree key.
     */
    function placeTop(places, lod) {
      const parent = parentTreeContext();
      const shorten = (c) => {
        if (!parent || !c.tree_id) return c.coord;
        if (c.tree_id === parent.id) {
          const suffix = c.coord.search(/[/|#]/);
          return suffix < 0 ? c.coord : c.coord.slice(suffix);
        }
        const child = c.tree_id === parent.hostId ? parent.host
          : state.connectionTreesById.get(c.tree_id) ?? state.overviewTreesById.get(c.tree_id);
        return child?.attached_tree_id === parent.id ? attachedCoordinateLabel(c.coord, child) : c.coord;
      };
      if (lod === 'focus') return mapStamps(places.list, shorten);
      return h('span', { class: 'addrs' }, ...placeLabels(places.list, shorten));
    }

    /** `@N`: the Card's places this map has not read, opening the Card to see every one. */
    function morePlaces(address, count, id) {
      if (!count) return null;
      const open = () => (id ? openStation(id) : go(address));
      return h('span', {
        class: 'more-places', role: 'button', tabindex: '0',
        onkeydown: (event) => { if (event.key === 'Enter' || event.key === ' ') { event.preventDefault(); event.stopPropagation(); open(); } },
        title: `Also at ${count} other place${count === 1 ? '' : 's'}: open the Card to see and copy every coordinate`,
        'aria-label': `Show ${count} more coordinate${count === 1 ? '' : 's'}`,
        onclick: (event) => { event.stopPropagation(); open(); },
      }, '@' + count);
    }

    /**
     * A station of a Connection tree: the same index card at the same level of detail, on the
     * card stock of its home tree (`--tree-h`), with its home address stamped in that tree's ink,
     * the curator's gloss pencilled under the title, a missing mount as an empty dashed place, and a
     * mounted tree root as a portal that names its tree.
     */
    function stationContent(el, card, n) {
      el.ztCardId = card?.card_id ?? card?.coordinate?.card_id ?? card?.station?.cardId ?? null;
      const st = card.station;
      const appearance = cardAppearance(card, { host: state.conn?.tree });
      const { missing } = appearance;
      const origin = missing || appearance.foreign || st.origin === 'root' ? st.origin : 'native';
      const linkedIn = state.linkedIn?.has(n.address);
      const linkedOut = state.linkedOut?.has(n.address);
      setClass(el, ['node', n.lod, 'role-' + n.role, 'station', origin, st.role,
        missing ? 'missing' : '', st.portal ? 'portal' : '', st.gloss ? 'glossed' : '',
        card.type && card.type !== 'idea' ? 'type-' + card.type + hubClass(card) : '',
        card.facet ? 'model-part' : '',
        n.folded ? 'folded' : '',
        linkedIn ? 'in' : '',
        linkedOut ? 'out' : '',
        !missing && spreads.has(st.home) ? 'on-table' : '',
      ].filter(Boolean).join(' '));
      // Every coordinate of the Card on its top row, as on any card; a missing mount has only its own.
      const here = { id: st.id, coord: card.address, tree: thisTree() };
      const places = missing ? { list: [{ ...here, home: false, current: true, status: 'missing' }], complete: true } : placesOf(st.home, here, appearance);
      const others = missing ? 0 : Math.max(0, (st.places || 1) - places.list.length);
      const signature = [n.lod, n.folded, el.ztCardId, card.address, card.title, card.type, card.facet, card.emphasis, card.level, card.form, card.inbound, card.excerpt, st.home, st.status, st.gloss, st.portal?.role, st.portal?.cards, st.portal?.tree, st.places, st.repeatCount, st.isFiling, others, placesKey(places, false)].join('\u0001');
      if (el.dataset.sig === signature) {
        if (el.dataset.appliedAppearanceSig !== appearanceSignature(appearance)) applyCardAppearance(el, appearance);
        return;
      }
      el.dataset.sig = signature;
      el.title = (missing ? `Missing mount: ${st.home} was deleted at home` : `${card.title} · from ${st.home}`)
        + (st.gloss ? `\n\n${st.gloss}` : '') + (card.excerpt ? `\n\n${card.excerpt}` : '');
      const fold = n.folded ? h('span', { class: 'badge fold', title: `${n.folded} more station${n.folded === 1 ? '' : 's'} filed behind`, text: '+' + n.folded }) : null;
      const title = h('span', { class: 't' + (card.title ? '' : ' untitled') }, card.title ? titleNodes(card.title) : 'untitled');
      const gone = missing ? h('span', { class: 'badge missing', title: 'Its Card was deleted at home; the station keeps its place, note and connections', text: 'missing' }) : null;
      const portal = st.portal ? h('span', { class: 'badge portal', text: CONN.portalLabel({ portal: st.portal }) }) : null;
      const repeat = repeatBadge(st.repeatCount);
      const type = missing ? null : typeStamp(card.type, null, card.facet, card.emphasis, card.level, card.form);
      if (n.lod === 'slip') {
        el.replaceChildren(...[placeTop(places, n.lod), title, gone, repeat, morePlaces(card.address, others, st.id), slipType(type), fold].filter(Boolean));
        applyCardAppearance(el, appearance, true);
        return;
      }
      el.replaceChildren(...[
        h('span', { class: 'top' },
          placeTop(places, n.lod),
          h('span', { class: 'badges' },
            gone, portal, repeat, morePlaces(card.address, others, st.id),
            type,
            card.inbound ? h('span', { class: 'badge in', title: `${card.inbound} tree connection(s) point here`, text: '←' + card.inbound }) : null,
            fold,
          ),
        ),
        title,
        n.lod === 'focus' && st.gloss ? h('span', { class: 'gloss', text: st.gloss }) : null,
        n.lod === 'focus' && card.excerpt ? h('span', { class: 'x' }, titleNodes(card.excerpt)) : null,
      ].filter(Boolean));
      applyCardAppearance(el, appearance, true);
    }

    /** The Connection tree being drawn, for the coordinates of its stations. */
    function thisTree() {
      return state.conn && state.conn.tree ? state.conn.tree.tree : '';
    }

    /**
     * The lifted card's head: the same stamps as the reader's, smaller (its home, where it stands
     * here, then every other coordinate), each copying what it prints, each other place with ↗.
     */
    function mapStamps(coords, shorten = (c) => c.coord) {
      const stamp = (c) => {
        const tree = coordinateTree(c);
        const role = tree.home_role ?? CONN.roleOf(tree.tree);
        const el = h('span', {
          class: 'stamp mini coord ' + role + (c.current ? ' current' : ''), role: 'button', tabindex: '0',
          dataset: { address: c.coord },
          title: `${c.coord}${c.home ? ' · home' : ''}${c.current ? ' · this place' : ''} · press to copy`,
          onclick: (event) => { event.stopPropagation(); copyAddress(c.coord, el).catch(fail); },
          onkeydown: (event) => { if (event.key === 'Enter' || event.key === ' ') { event.preventDefault(); event.stopPropagation(); copyAddress(c.coord, el).catch(fail); } },
        }, h('span', { class: 'addr-text', text: shorten(c) }), h('span', { class: 'addr-said', role: 'status' }));
        return applyTreeInk(el, tree, (style) => {
          el.setAttribute('aria-label', `Copy ${c.coord}${c.home ? ', home' : ''}${c.current ? ', current location' : ''}${style?.name ? `, ${style.name}` : ''}`);
        });
      };
      const ordered = [...coords].sort((a, b) => (a.home ? 0 : 1) - (b.home ? 0 : 1));
      const tab = (c) => applyTreeInk(h('span', {
        class: 'open-tab mini', role: 'button', tabindex: '0',
        title: `Show ${c.coord} in ${treeName(c.tree)}`, 'aria-label': `Show ${c.coord} in ${treeName(c.tree)}`,
        onclick: (event) => { event.stopPropagation(); Promise.resolve().then(() => openPlace(c)).catch(fail); },
        onkeydown: (event) => { if (event.key === 'Enter' || event.key === ' ') { event.preventDefault(); event.stopPropagation(); openPlace(c); } },
      }, '↗'), coordinateTree(c));
      return h('span', { class: 'stamps mini' }, ...ordered.flatMap((c) => (c.current ? [stamp(c)] : [stamp(c), tab(c)])));
    }

    function repeatBadge(count) {
      return count > 1 ? h('span', { class: 'badge coordinate-repeat', title: `${count} Coordinates of this Card in this tree`, text: '×' + count }) : null;
    }

    /** A bundle (#239): the slips a long list's window leaves out, as one thick stack of slip
     *  edges. It is thicker the more slips it holds, names how many and which, and a click
     *  riffles through them. */
    function bundleContent(el, n) {
      setClass(el, 'node bundle ' + (n.count >= 1000 ? 'thick-3' : n.count >= 100 ? 'thick-2' : 'thick-1'));
      const from = pathOf(n.from);
      const through = pathOf(n.through);
      const signature = [n.count, n.cards, from, through].join('\u0001');
      if (el.dataset.sig === signature) return;
      el.dataset.sig = signature;
      const short = (address) => { const slash = address.indexOf('/'); return slash > 4 ? '…' + address.slice(slash) : address; };
      const behind = n.cards > n.count ? `, ${n.cards} cards with their successors` : '';
      el.title = `${n.count} slip${n.count === 1 ? '' : 's'} filed here, ${from} … ${through}${behind} · click to riffle through them`;
      el.setAttribute('aria-label', el.title);
      el.replaceChildren(
        h('span', { class: 'count', text: '+' + n.count }),
        h('span', { class: 'range', text: `${short(from)} … ${short(through)}` }),
      );
    }

    const requestHoverPaint = onNextFrame(repaintCrossings);

    function make(n) {
      const address = n.address;
      const bundle = n.kind === 'bundle';
      const el = h('button', {
        class: 'node',
        onclick: (event) => {
          event.stopPropagation();
          if (bundle) { riffle(address); return; }
          const card = state.outline.card.get(address);
          const home = card.homeAddress || card.address;
          const occurrence = state.byCoordId.get(address);
          if (state.conn || occurrence?.status === 'missing') { openStation(address); return; }
          // Alt-click marks a span from the open card through this one (S7, #235).
          if (event.altKey && occurrence?.is_filing !== false) { markSpan(home); return; }
          // Shift-click lays the card on the Table, or takes it back, without leaving the Map.
          if (event.shiftKey) { toggleTable(home); render(); return; }
          if (occurrence?.is_filing === false) openStation(address);
          else go(home);
        },
        onpointerenter: bundle ? null : () => { hovered = address; requestHoverPaint(); },
        onpointerleave: bundle ? null : () => { if (hovered === address) { hovered = null; requestHoverPaint(); } },
      });
      if (!bundle && !state.conn) wireDrag(el, address);
      if (!bundle) wireCardStyle(el, () => {
        const card = state.outline?.card.get(address);
        const place = card?.station ?? card?.coordinate;
        const home = place?.status === 'missing' ? null : place?.home ?? card?.homeAddress ?? card?.address;
        return { at: home, cardId: el.ztCardId ?? lookupNode(home)?.card_id ?? null };
      });
      els.set(address, el);
      $('#nodes').append(el);
      return el;
    }

    /** Riffle a bundle: the list's window moves to the slips it held; the Pointer stays. */
    function riffle(address) {
      const bundle = view && view.index.get(address);
      if (!bundle || bundle.kind !== 'bundle') return;
      windows = { ...windows, [bundle.parent]: bundle.anchor };
      render();
    }

    /** Make the drawn elements exactly the nodes in `want` (#241): create those that came into
     *  view, refresh them, and drop the rest; a Card that left the lens fades out first. */
    function sync(want, born, start) {
      const outline = state.outline;
      const marked = spanActive();
      let changed = false;
      for (const id of want) {
        const n = view.index.get(id);
        if (!n) continue;
        let el = els.get(id);
        if (!el) {
          changed = true;
          el = make(n);
          if (born.has(id)) el.classList.add('entering');
          // A new element starts where the move starts, never at the plane's corner.
          const g = start.get(id) || n;
          el.ztAt = `translate(${g.x}px, ${g.y}px)`;
          el.style.transform = el.ztAt;
        }
        if (n.kind === 'bundle') bundleContent(el, n);
        else {
          const card = outline.card.get(id);
          el.dataset.address = card.address;
          if (state.byCoordId.has(id)) el.dataset.coordId = id;
          else delete el.dataset.coordId;
          el.classList.toggle('in-span', marked && spanMark.coordIds.has(id));
          content(el, card, n, outline);
          trackPending(el);
          if (partStarts.has(n.address)) el.dataset.part = partStarts.get(n.address);
          else delete el.dataset.part;
        }
        const w = n.w + 'px';
        const hgt = n.h + 'px';
        if (el.style.width !== w) el.style.width = w;
        if (el.style.height !== hgt) el.style.height = hgt;
      }
      for (const [address, el] of els) {
        if (want.has(address)) continue;
        changed = true;
        els.delete(address);
        if (pendingNodes.delete(el)) el.classList.remove('pending-target');
        if (view.index.has(address)) el.remove(); // still in the lens, only out of view
        else { el.classList.add('leaving'); leaving.push(el); }
      }
      return changed;
    }

    function clearLeaving() {
      for (const el of leaving) el.remove();
      leaving = [];
    }

    function clearMarks() {
      clearTimeout(marks);
      marks = 0;
      for (const el of els.values()) if (el.classList.contains('entering')) el.classList.remove('entering');
      clearLeaving();
    }

    /** One timer per render settles every mark it set (#240). */
    function settleMarks() {
      clearTimeout(marks);
      marks = setTimeout(clearMarks, 400);
    }

    /** Where the camera should be: a view that fits is centred and stays still; a larger
     *  one follows the Pointer, held a little left of centre and in the upper third. */
    function cameraTarget(k) {
      const { w: vw, h: vh } = viewportSize();
      const b = view.bounds;
      const f = view.index.get(view.focus);
      const top = stageTop();
      const room = { w: vw - 64, h: vh - top - 56 };
      const reach = 110; // Link arcs swing out to the right of the cards.
      let x; let y;
      if ((b.w + reach) * k <= room.w) x = 32 + (room.w - (b.w + reach) * k) / 2;
      else {
        // Show the right edge (the pointer's successors) and as much context to the left
        // as fits, but never push the pointer card itself out of view.
        const lo = vw - 32 - (f.x + f.w) * k;
        const hi = 32 - f.x * k;
        x = Math.min(40, Math.max(lo, Math.min(hi, vw - 32 - b.w * k)));
      }
      if (b.h * k <= room.h) y = top + (room.h - b.h * k) / 2;
      else {
        y = top + room.h * 0.36 - (f.y + f.h / 2) * k;
        y = Math.min(top + 10, Math.max(vh - 56 - b.h * k, y));
      }
      return { x, y, k };
    }

    /** Move the drawn cards to `geometry`; only `transform` is written, and only when it changed. */
    function place(geometry) {
      for (const [address, el] of els) {
        const g = geometry.get(address);
        if (!g) continue;
        const transform = `translate(${g.x}px, ${g.y}px)`;
        if (el.ztAt !== transform) { el.style.transform = transform; el.ztAt = transform; }
      }
    }

    function edgeEnd(edge, end) {
      const value = edge[end];
      return edge[`${end}_coord_id`] || edge[`${end}_placement_id`] || coordId(value)
        || (typeof value === 'string' ? keyOf(value) : null);
    }

    function connectionIndex(outline) {
      if (outline.incidentEdges) return outline.incidentEdges;
      let index = legacyIncidentEdges.get(outline);
      if (index) return index;
      index = new Map();
      for (const edge of state.tree.coordEdges ?? state.conn?.tree.connections ?? []) {
        const from = edgeEnd(edge, 'from');
        const to = edgeEnd(edge, 'to');
        if (!from || !to || from === to) continue;
        for (const id of [from, to]) {
          if (!index.has(id)) index.set(id, []);
          index.get(id).push(edge);
        }
      }
      legacyIncidentEdges.set(outline, index);
      return index;
    }

    const ARC_LIMIT = 10;

    /** Choose the edges once for this lens, visible set, and hover. */
    function prepareVisibleEdges(geometry = drawn) {
      const edges = $('#edges');
      const keep = new Set();
      edgePlan = [];
      const put = (key, from, to, cls, { edge, lane, line } = {}) => {
        keep.add(key);
        let path = paths.get(key);
        if (!path) { path = svg('path', {}); paths.set(key, path); edges.append(path); }
        if (path.ztCls !== cls) { path.setAttribute('class', cls); path.ztCls = cls; }
        if (line) {
          const said = CONN.crossingText(line);
          if (path.ztSaid !== said) {
            const title = svg('title', {});
            title.textContent = said;
            path.replaceChildren(title);
            path.ztSaid = said;
          }
        }
        edgePlan.push({ key, path, from, to, edge, lane, dirty: true });
      };
      const seen = (a, b) => els.has(a) || els.has(b);
      for (const edge of view.edges) {
        if (!seen(edge.from, edge.to)) continue;
        if (geometry.has(edge.from) && geometry.has(edge.to)) {
          put('e' + edge.from + '>' + edge.to, edge.from, edge.to, 'e-' + edge.kind + (edge.hot ? ' hot' : ''), { edge });
        }
      }
      const focus = geometry.get(view.focus);
      // In a Connection projection the lens uses the same assertions that are painted below.
      if (focus && !state.conn) {
        const near = structural(view.focus);
        // A card with many Links draws its nearest arcs in full and the rest as faint hairlines, so
        // a structure card never lays a wall of dashes over the map (GUI-04); hovering a card still
        // peeks its own arcs in full.
        const arcs = [];
        for (const address of state.linkedOut || []) {
          const b = geometry.get(address);
          if (b && seen(view.focus, address) && !near.has(address)) arcs.push({ address, b, out: true });
        }
        for (const address of state.linkedIn || []) {
          const b = geometry.get(address);
          if (b && seen(view.focus, address) && !near.has(address) && !state.linkedOut.has(address)) arcs.push({ address, b, out: false });
        }
        const reach = (b) => Math.abs(b.y + b.h / 2 - focus.y - focus.h / 2) + Math.abs(b.x - focus.x) / 2;
        if (arcs.length > ARC_LIMIT) arcs.sort((x, y) => reach(x.b) - reach(y.b));
        arcs.forEach(({ address, out }, i) => put((out ? 'o' : 'i') + address,
          out ? view.focus : address, out ? address : view.focus,
          'e-link ' + (out ? 'out' : 'in') + (i >= ARC_LIMIT ? ' faint' : '')));
        // Term edges only while they are shown (S16, #158): dotted pencil, bowed a little wider than
        // an ordinary arc so the two never lie on one line.
        for (const address of state.termOut || []) {
          if (geometry.has(address) && seen(view.focus, address) && !near.has(address)) put('t' + address, view.focus, address, 'e-term out', { lane: 18 });
        }
        for (const address of state.termIn || []) {
          if (geometry.has(address) && seen(view.focus, address) && !near.has(address) && !state.termOut.has(address)) {
            put('u' + address, address, view.focus, 'e-term in', { lane: 18 });
          }
        }
      }
      const incident = connectionIndex(state.outline);
      const nearbyEdges = new Set(incident.get(view.focus));
      if (hovered && hovered !== view.focus) for (const edge of incident.get(hovered) || []) nearbyEdges.add(edge);
      for (const edge of nearbyEdges) {
        const from = edgeEnd(edge, 'from');
        const to = edgeEnd(edge, 'to');
        if (geometry.has(from) && geometry.has(to) && seen(from, to)) {
          put('coord:' + edge.connection_id, from, to, 'e-cross conn hot', { lane: 24 });
        }
      }
      // The projection (D4): the Connection trees that cross this tree, drawn for the focus and the
      // hand, or whole with the Crossings switch. A Connection tree's own colour is the Literature ink.
      if (state.tree && state.tree.crossings) {
        if (state.tree.crossIndexOf !== state.tree.crossings) {
          state.tree.crossIndex = CONN.crossingIndex(state.tree.crossings);
          state.tree.crossIndexOf = state.tree.crossings;
        }
        const index = state.tree.crossIndex;
        const lines = state.crossEdges
          ? CONN.crossingCandidates(index, els.keys(), pathOf, $('#cross-source').hidden ? null : state.crossSourceTreeId)
          : CONN.visibleCrossings(index, view.focus, hovered, false, null);
        const candidates = (id, at, targets) => targets.length ? targets : [keyOf(at), id];
        const choose = (keys, skip) => {
          for (const key of [view.focus, hovered]) if (key !== skip && keys.includes(key) && geometry.has(key)) return key;
          return keys.find((key) => key !== skip && geometry.has(key));
        };
        let hotLines = 0;
        for (const line of lines) {
          const fromKeys = candidates(line.fromId, line.from, line.fromTargets);
          const toKeys = candidates(line.toId, line.to, line.toTargets);
          let from = choose(fromKeys);
          const to = choose(toKeys, from) || choose(toKeys);
          if (from === to) from = choose(fromKeys, to) || from;
          if (!geometry.has(from) || !geometry.has(to) || !seen(from, to)) continue;
          const touches = from === view.focus || to === view.focus;
          const cls = 'e-cross ' + (line.kind === 'connection' ? 'conn' : line.hops ? 'via' : line.edge)
            + (touches ? (++hotLines > ARC_LIMIT ? ' faint' : ' hot') : '');
          // Bowed out to the right a step wider than a Term arc, so it never lies on a Link arc; the
          // lines of one pair of Cards (two assertions, two trees) lie side by side, one lane each.
          put(line.key, from, to, cls, { lane: 40 + line.lane * 14, line });
        }
      }
      if (hovered && hovered !== view.focus && geometry.has(hovered) && !state.conn) {
        const near = structural(hovered);
        const split = ZtLayout.edgeSplit(state.outline.card.get(hovered), state.termEdges);
        for (const target of split.links) {
          if (geometry.has(target) && target !== hovered && !near.has(target)) put('h' + target, hovered, target, 'e-link peek');
        }
        for (const target of split.terms) {
          if (geometry.has(target) && target !== hovered && !near.has(target)) put('g' + target, hovered, target, 'e-term peek', { lane: 18 });
        }
      }
      for (const [key, path] of paths) if (!keep.has(key)) { path.remove(); paths.delete(key); }
    }

    function paintEdgeGeometry(geometry, movedIds) {
      for (const e of edgePlan) {
        if (movedIds && !movedIds.has(e.from) && !movedIds.has(e.to) && !e.dirty) continue;
        const a = geometry.get(e.from);
        const b = geometry.get(e.to);
        if (!a || !b) continue;
        // A crossing can project both ends onto one occurrence. Give it separate anchors.
        const loop = e.from === e.to;
        const d = e.edge ? ZtLayout.edgePath(e.edge, a, b)
          : ZtLayout.linkArc(loop ? { ...a, y: a.y - 5 } : a, loop ? { ...b, y: b.y + 5 } : b, e.lane);
        if (e.path.ztD !== d) { e.path.setAttribute('d', d); e.path.ztD = d; }
        e.dirty = false;
      }
    }

    function repaintCrossings() {
      if (!view || !onMap()) return;
      prepareVisibleEdges();
      paintEdgeGeometry(drawn);
    }

    /** Cards the tree structure already ties to `address`: its parent, its Side branches, and the
     *  run of Direct successors that stands under it on the stem. A Link arc to one adds nothing. */
    function structural(address) {
      const outline = state.outline;
      const { directOf, sidesOf } = mapStructure(outline);
      return new Set([outline.up.get(address), outline.card.get(address)?.parent,
        directOf.get(address), ...(sidesOf.get(address) || [])]);
    }

    /** The lens nodes the camera sees, each at its geometry in `geometry` (#241). */
    function inView(geometry, cameraAt) {
      const { w, h: hgt } = viewportSize();
      const rect = ZtLayout.worldRect(cameraAt, w, hgt);
      const placed = view.nodes.map((n) => ({ address: n.address, ...(geometry.get(n.address) || n) }));
      return ZtLayout.visible(placed, rect, margin(rect));
    }

    /** After the camera moved (a pan, a zoom, a fit, the end of a glide): draw what came into
     *  view and drop what left it. */
    function cull(settled = false) {
      if (!view || !focusOf() || state.mode !== 'map') return;
      const changed = sync(inView(drawn, cam), new Set(), drawn);
      const lostHover = hovered && !els.has(hovered);
      if (lostHover) hovered = null;
      place(drawn);
      if (settled || changed || lostHover) {
        prepareVisibleEdges();
        paintEdgeGeometry(drawn);
      }
    }

    function glide(from, to, moving, camFrom, camTo, ms) {
      stopMotion();
      const id = frame;
      gliding = true;
      const t0 = performance.now();
      const geometry = new Map(to);
      for (const address of moving) {
        const { x, y } = from.get(address);
        const { w, h } = to.get(address);
        geometry.set(address, { x, y, w, h });
      }
      drawn = geometry;
      place(geometry);
      prepareVisibleEdges(to);
      paintEdgeGeometry(geometry);
      const step = (now) => {
        if (id !== frame) return;
        const t = ms <= 0 || reduceMotion() ? 1 : Math.min(1, (now - t0) / ms);
        const e = 1 - Math.pow(1 - t, 3);
        cam.x = lerp(camFrom.x, camTo.x, e); cam.y = lerp(camFrom.y, camTo.y, e); cam.k = lerp(camFrom.k, camTo.k, e);
        applyCamera();
        if (t >= 1) {
          drawn = to;
          gliding = false;
          cull(true);
          return;
        }
        for (const address of moving) {
          const a = from.get(address); const b = to.get(address);
          geometry.set(address, { x: lerp(a.x, b.x, e), y: lerp(a.y, b.y, e), w: b.w, h: b.h });
        }
        place(geometry);
        paintEdgeGeometry(geometry, moving);
        requestAnimationFrame(step);
      };
      requestAnimationFrame(step);
    }

    function stopMotion() {
      ++frame;
      gliding = false;
      if (culling) cancelAnimationFrame(culling);
      culling = 0;
    }

    /** What the lens centres on: the open Card, or at a station the station's own summary. */
    function focusOf() {
      if (state.conn && state.mode === 'map') return state.conn.focusCard;
      if (state.card) return state.card;
      const missing = missingCoordinate();
      return missing ? { address: missing.coord, tree: state.tree.tree, outbound: [], inbound: [] } : null;
    }

    function render() {
      spanActive();
      const card = focusOf();
      const outline = state.outline;
      if (!card || !outline) return;
      clearLeaving();
      const focus = (state.conn || !state.activeCoordId) ? keyOf(card.address) : state.activeCoordId;
      const homeKey = (at) => state.tree.byHome?.get(at) ?? keyOf(at);
      const inTree = (key) => outline.card.has(key) && key !== focus;
      // A Model Card's Links to its own parts are its table of contents (its 结构 list), not its
      // reasoning: they draw no pointer thread (#203).
      const ownParts = card.model && card.model.head && card.model.head.address === card.address ? new Set((card.model.parts || []).map((p) => p.address)) : null;
      const outbound = [...new Set(card.outbound.filter((link) => !link.broken && !ownParts?.has(link.address))
        .map((link) => homeKey(link.address)).filter(inTree))];
      // Where a part (range block) of the open Card's model starts on the main line, its node
      // carries the part's name (#203); the label is drawn above the node and moves no Card.
      partStarts = new Map();
      if (card.model && card.model.blocks) {
        let last = null;
        for (const b of card.model.blocks) if (b.part && b.part !== last) { partStarts.set(homeKey(b.head), b.part); last = b.part; }
      }
      // The in-tree sources come apart from the lean inbound list (#255); `null` means more than
      // sixteen, which draw no arcs. An older answer without the field keeps the whole list.
      const foreignMount = state.activeCoordId && card.tree !== state.tree.tree;
      const localSources = foreignMount ? state.prepared?.localInbound : null;
      let inbound;
      if (localSources) {
        const sources = localSources.get(card.address);
        inbound = sources?.size <= 16 ? [...sources].filter(inTree) : [];
      } else {
        const sources = card.inbound_near === undefined || foreignMount
          ? card.inbound.map((link) => link.address) : card.inbound_near || [];
        inbound = sources.map(homeKey).filter(inTree);
      }
      const preferred = homeKey(card.address);
      const summaryOf = (at) => {
        const summary = outline.card.get(at);
        if (!summary || preferred === focus || at === focus || !summary.links.includes(preferred)) return summary;
        const retarget = (key) => key === preferred ? focus : key;
        return { ...summary, links: summary.links.map(retarget),
          kinds: Object.fromEntries(Object.entries(summary.kinds || {}).map(([key, kind]) => [retarget(key), kind])),
          ordinary_and_term: (summary.ordinary_and_term || []).map(retarget),
          term_use_targets: (summary.term_use_targets || []).map(retarget) };
      };
      // The lens shows the same Cards whether Term edges are drawn or not (S16, #158): the switch
      // only adds or removes the dotted Term arcs, so no Card moves when it is pressed.
      const arcs = ZtLayout.focusEdges(summaryOf, focus, outbound, inbound, state.termEdges);
      state.linkedOut = new Set(arcs.out);
      state.linkedIn = new Set(arcs.in);
      state.termOut = new Set(arcs.termOut);
      state.termIn = new Set(arcs.termIn);
      const host = mapHostId();
      const fresh = !view || view.tree !== state.tree.tree || view.host !== host;
      if (fresh || windowsFor !== focus) { windows = {}; windowsFor = focus; }
      view = ZtLayout.focusLens(outline, focus, {
        links: arcs.lens, expandAll: state.expandAll, windows,
      });
      view.tree = state.tree.tree;
      view.host = host;

      const to = new Map(view.nodes.map((n) => [n.address, { x: n.x, y: n.y, w: n.w, h: n.h }]));
      // Reading needs legible type: navigating out of a zoomed-out overview zooms back in.
      const k = fresh || cam.k < 0.8 ? 1 : cam.k;
      const target = cameraTarget(k);
      const from = fresh ? new Map() : new Map(drawn);
      if (fresh) {
        hovered = null;
        for (const el of els.values()) el.remove();
        for (const path of paths.values()) path.remove();
        els.clear(); paths.clear();
        pendingNodes.clear();
      }
      // A newly shown card slides out from behind its nearest card already on screen.
      if (!fresh) {
        for (const n of view.nodes) {
          if (from.has(n.address)) continue;
          let at = n.kind === 'bundle' ? n.parent : outline.up.get(n.address);
          while (at != null && !from.has(at)) at = outline.up.get(at);
          const origin = at != null ? from.get(at) : null;
          if (origin) from.set(n.address, { x: origin.x, y: origin.y, w: n.w, h: n.h });
        }
      }
      if (hovered && !to.has(hovered)) hovered = null;
      const edges = $('#edges');
      edges.setAttribute('width', view.bounds.w + 400);
      edges.setAttribute('height', view.bounds.h + 40);
      const { w: vw, h: vh } = viewportSize();
      const a = ZtLayout.worldRect(cam, vw, vh);
      const b = ZtLayout.worldRect(target, vw, vh);
      const x = Math.min(a.x, b.x); const y = Math.min(a.y, b.y);
      const plan = ZtLayout.glidePlan(from, to, { x, y, w: Math.max(a.x + a.w, b.x + b.w) - x, h: Math.max(a.y + a.h, b.y + b.h) - y }, GLIDE_LIMIT);
      if (fresh || plan.snap || reduceMotion()) {
        stopMotion();
        const want = inView(to, target);
        if (hovered && !want.has(hovered)) hovered = null;
        drawn = to;
        Object.assign(cam, target);
        sync(want, new Set(), to);
        clearMarks();
        place(to);
        prepareVisibleEdges();
        paintEdgeGeometry(drawn);
        applyPlaneTransforms();
        return;
      }
      const born = new Set([...to.keys()].filter((id) => !drawn.has(id)));
      // Draw what the camera sees now and where it goes, so the glide shows its whole path.
      const want = new Set([...inView(from, cam), ...inView(to, target)]);
      sync(want, born, from);
      settleMarks();
      glide(from, to, plan.moving, { ...cam }, target, 360);
    }

    return {
      render,
      repaintAppearance(change) {
        for (const el of els.values()) repaintCardFace(el, change);
      },
      stopMotion,
      markPending() {
        for (const el of pendingNodes) el.classList.remove('pending-target');
        pendingNodes.clear();
        const target = state.navigation?.pending && state.navigation.pendingTarget;
        if (!target) return;
        const el = els.get(target.startsWith('place:') ? target.slice(6) : keyOf(target));
        if (el) trackPending(el);
      },
      // The stage counts the lens's Cards, not its bundles and not the drawn elements.
      shownCount: () => view?.shownCount ?? view?.nodes.filter((n) => n.kind !== 'bundle').length ?? 0,
      repaintCrossings,
      fit() {
        if (!view) return;
        const { w: vw, h: vh } = viewportSize();
        const room = { w: vw - 64, h: vh - stageTop() - 56 };
        // GUI-16: a tree too big for the stage fits only down to a scale where its cards still read;
        // the camera keeps the focus in view and the rest is a pan away.
        const k = Math.max(FIT_FLOOR, Math.min(1.1, room.w / (view.bounds.w + 110), room.h / view.bounds.h));
        const target = cameraTarget(k);
        // Draw what the fitted view will show before the camera starts to move.
        sync(new Set([...inView(drawn, cam), ...inView(drawn, target)]), new Set(), drawn);
        glide(drawn, drawn, new Set(), { ...cam }, target, 300);
      },
      /** The camera moved outside a glide: one cull pass on the next frame. */
      cameraMoved() {
        if (gliding || culling) return;
        culling = requestAnimationFrame(() => { culling = 0; cull(); });
      },
      reset() {
        stopMotion();
        clearMarks();
        hovered = null;
        view = null;
        drawn = new Map();
        edgePlan = [];
      },
    };
  })();

  // The smallest scale Fit to view goes to on the Map: below it a card's title stops being readable.
  const FIT_FLOOR = 0.45;
  function applyPlaneTransforms() {
    const cam = camera.map;
    $('#plane').style.transform = `translate(${cam.x}px, ${cam.y}px) scale(${cam.k})`;
    const t = camera.table;
    $('#table-plane').style.transform = `translate(${t.x}px, ${t.y}px) scale(${t.k})`;
  }

  function applyCamera() {
    applyPlaneTransforms();
    // The Map draws only what the camera sees (#241): a pan or zoom draws what came into view.
    if (onMap()) map.cameraMoved();
  }

  function fitView() {
    if (state.mode === 'constellation') sky.fit();
    else if (state.mode === 'table') tableView.fit(true, true);
    else map.fit();
  }

  function zoomAt(factor, px, py) {
    if (state.mode === 'constellation') { sky.zoom(factor, px, py); return; }
    const cam = planeCamera();
    const k = Math.max(0.2, Math.min(2.5, cam.k * factor));
    cam.x = px - (px - cam.x) * (k / cam.k);
    cam.y = py - (py - cam.y) * (k / cam.k);
    cam.k = k;
    applyCamera();
  }

  // A hand that carries a card or the view selects no words on its way: nothing in the views
  // is selectable (see app.css), and while a press that began in them lasts, nothing on the
  // page is.
  function installSteadyHand() {
    const viewport = $('#viewport');
    const release = () => document.body.classList.remove('holding');
    viewport.addEventListener('pointerdown', (event) => {
      if (event.button !== 0 || isTyping(event.target)) return;
      document.body.classList.add('holding');
      window.getSelection()?.removeAllRanges();
    }, { capture: true });
    window.addEventListener('pointerup', release, { capture: true });
    window.addEventListener('pointercancel', release, { capture: true });
    window.addEventListener('blur', release);
    document.addEventListener('selectstart', (event) => {
      if (document.body.classList.contains('holding')) event.preventDefault();
    });
    // Keep native image and URL drags out of the view while allowing the Map's own drags.
    viewport.addEventListener('dragstart', (event) => { if (!dragFrom) event.preventDefault(); });
  }

  function installPanZoom() {
    const viewport = $('#viewport');
    let drag = null;
    viewport.addEventListener('pointerdown', (event) => {
      if (event.button !== 0 || event.target.closest('.stack, .desk, .tcard, .reach, .table-hand, .table-empty, .ask-bar')) return;
      // A press on a Map card opens it, unless the hand moves: then it pans the view too.
      drag = { x: event.clientX, y: event.clientY, moved: false, captured: false, pointer: event.pointerId };
    });
    viewport.addEventListener('pointermove', (event) => {
      // A press released outside the view, before it moved, left no pointerup here.
      if (drag && !drag.captured && event.buttons === 0) drag = null;
      if (!drag) { if (state.mode === 'constellation') sky.hover(event); return; }
      const dx = event.clientX - drag.x; const dy = event.clientY - drag.y;
      if (!drag.moved && Math.abs(dx) + Math.abs(dy) <= 3) return;
      if (!drag.captured) {
        // Captured only once it moves, so a click still reaches the card pressed.
        drag.captured = true;
        try { viewport.setPointerCapture(drag.pointer); } catch { /* a pointer the browser no longer tracks */ }
        viewport.classList.add('dragging');
      }
      drag.moved = true;
      drag.x = event.clientX; drag.y = event.clientY;
      if (state.mode === 'constellation') sky.pan(dx, dy);
      else { const cam = planeCamera(); cam.x += dx; cam.y += dy; applyCamera(); }
    });
    const end = (event) => {
      if (drag && !drag.moved && state.mode === 'constellation') sky.click(event);
      drag = null;
      viewport.classList.remove('dragging');
    };
    viewport.addEventListener('pointerup', end);
    viewport.addEventListener('pointercancel', () => { drag = null; viewport.classList.remove('dragging'); });
    viewport.addEventListener('pointerleave', () => { if (state.mode === 'constellation') sky.leave(); });
    viewport.addEventListener('wheel', (event) => {
      if (state.mode === 'map' && !state.card) return; // the desk scrolls normally
      event.preventDefault();
      const rect = viewport.getBoundingClientRect();
      if (event.ctrlKey || event.metaKey || state.mode === 'constellation') {
        zoomAt(Math.exp(-event.deltaY * 0.0022), event.clientX - rect.left, event.clientY - rect.top);
      } else {
        const cam = planeCamera();
        cam.x -= event.deltaX; cam.y -= event.deltaY; applyCamera();
      }
    }, { passive: false });
    for (const button of document.querySelectorAll('[data-zoom]')) {
      button.addEventListener('click', () => {
        const kind = button.dataset.zoom;
        if (kind === 'fit') return fitView();
        zoomAt(kind === 'in' ? 1.2 : 1 / 1.2, viewport.clientWidth / 2, viewport.clientHeight / 2);
      });
    }
  }

  // ---------------------------------------------------------------- spreads
  // A Spread is a set of Cards laid out together on the Table: which Cards, where each lies,
  // and which lies on top (the last listed). The archive keeps them (src/spread.rs) and moves
  // them with their Cards; every change here is saved a moment later. A question's proposal is a
  // temporary Table instead (`preview`): it decks the proposed Cards without touching the saved
  // document, so Cancel puts the previous Spread back and Keep is the one action that saves.
  const spreads = (() => {
    const normalize = (value) => {
      const trim = (text) => text.replace(/^\p{White_Space}+|\p{White_Space}+$/gu, '');
      const round = (n) => Math.sign(n) * Math.round(Math.min(Math.abs(n), 1e6) * 10) / 10;
      const kept = value.spreads.map((spread) => {
        const last = new Map(spread.cards.map((card, index) => [trim(card.at), index]));
        const cards = spread.cards.flatMap(({ at, x, y }, index) => last.get(trim(at)) === index
          ? [{ at: trim(at), x: round(x), y: round(y) }] : []);
        const question = spread.question == null ? '' : trim(spread.question);
        return { id: trim(spread.id), name: [...trim(spread.name)].slice(0, 80).join(''), cards,
          ...(question ? { question } : {}) };
      });
      return { current: kept.some((spread) => spread.id === value.current) ? value.current : kept[0]?.id ?? null, spreads: kept };
    };
    const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
    const empty = { current: null, spreads: [] };
    let base = null;
    let doc = null;
    let spreadsGeneration = 0;
    let editGen = 0;
    let ackGen = 0;
    let preview = null;
    let dirty = false;
    let timer = 0;
    let inFlight = null;
    let sent = null;
    let sentBase = null;
    let sentGen = 0;
    let conflict = null;
    const newId = () => Date.now().toString(36) + Math.random().toString(36).slice(2, 6);

    async function save(generation) {
      while (generation === spreadsGeneration && dirty) {
        if (!sent) {
          sent = normalize(doc);
          sentBase = base ?? empty;
          sentGen = editGen;
        }
        // Hold the exact pair through an ambiguous failure. The archive can acknowledge the same
        // request again even if it committed the first time and the reply was lost.
        const body = { base: sentBase, doc: sent };
        let saved;
        try {
          const answer = await api('spreads', body);
          if (generation !== spreadsGeneration) return;
          saved = answer.saved ?? answer;
          if (!Array.isArray(saved.spreads)) throw new Error('the archive did not acknowledge the Spread save');
          saved = normalize(saved);
        } catch (error) {
          if (generation !== spreadsGeneration) return;
          if (error.code === 'spread_conflict') conflict = error;
          const transient = !error.status || error.status >= 500 || error.name === 'AbortError';
          if (conflict || !transient) sent = sentBase = null;
          throw error;
        }
        base = saved;
        ackGen++;
        if (sentGen === editGen || same(normalize(doc), saved)) {
          doc = normalize(saved);
          dirty = false;
        }
        sent = sentBase = null;
      }
    }

    const self = {
      get doc() { return doc ?? empty; },
      now: () => preview || doc?.spreads.find((spread) => spread.id === doc.current) || null,
      newId,
      /** Whether the Table is a question's temporary Table rather than a saved Spread. */
      previewing: () => !!preview,
      /** The Card a proposal holds: the temporary Table squares it up and lifts it. */
      held: () => (preview ? preview.held : null),
      /** Deck a question's proposal on the temporary Table; nothing is saved. */
      begin(proposal) {
        preview = proposal;
        renderTableCount();
        tableView.refreshReach();
      },
      /** Put the previous Spread back: the saved document was never touched. */
      end() {
        if (!preview) return;
        preview = null;
        renderTableCount();
        tableView.refreshReach();
      },
      /**
       * Keep the temporary Table as the ordinary Spread document `kept` says, and save it now. The
       * answer resolves once the archive has it; a failed save leaves the Spread on the Table to be
       * saved again with the next Table change (its local document is still the reader's).
       */
      adopt(kept) {
        preview = null;
        doc = normalize(kept);
        self.changed();
        return self.flush();
      },
      /** The Spread on the Table, made when the first Card is laid down. */
      ensure() {
        if (preview) return preview;
        doc ??= normalize(empty);
        let spread = self.now();
        if (!spread) {
          spread = { id: newId(), name: `Spread ${doc.spreads.length + 1}`, cards: [] };
          doc.spreads.push(spread);
          doc.current = spread.id;
        }
        return spread;
      },
      create(name) {
        doc ??= normalize(empty);
        const spread = { id: newId(), name, cards: [] };
        doc.spreads.push(spread);
        doc.current = spread.id;
        self.changed();
        return spread;
      },
      has: (address) => !!self.now()?.cards.some((card) => card.at === address),
      /** The Cards on the Table that still exist, in the order they lie (the last on top). */
      cards: () => (self.now()?.cards || []).filter((card) => !missingNodes.has(card.at) || lookupNode(card.at)),
      changed() {
        // A proposal is a temporary Table: its Cards and places live in the preview, never in the
        // saved document, so nothing is written for them.
        if (preview) { renderTableCount(); return; }
        editGen++;
        dirty = true;
        clearTimeout(timer);
        timer = setTimeout(() => self.flush().catch(fail), 450);
        renderTableCount();
        hydrateSpreads();
        // The Cards on the Table are the distant slot's exclusions: a new set is a new read.
        tableView.refreshReach();
        requestDistant();
      },
      async flush() {
        clearTimeout(timer);
        const generation = spreadsGeneration;
        if (conflict) throw conflict;
        if (inFlight) {
          await inFlight;
          if (generation === spreadsGeneration && dirty) return self.flush();
          return;
        }
        if (!dirty) return;
        inFlight = save(generation).finally(() => { if (generation === spreadsGeneration) inFlight = null; });
        return inFlight;
      },
      reset() {
        clearTimeout(timer);
        timer = 0;
        spreadsGeneration++;
        base = doc = preview = inFlight = sent = sentBase = conflict = null;
        dirty = false;
        editGen = ackGen = sentGen = 0;
      },
      stamp: () => ({ spreadsGeneration, editGen, ackGen }),
      canTake: (stamp) => stamp.spreadsGeneration === spreadsGeneration && stamp.editGen === editGen
        && stamp.ackGen === ackGen && !dirty && !inFlight && !conflict,
      take(remote, stamp) {
        if (!self.canTake(stamp)) return;
        if (!Array.isArray(remote.spreads)) return;
        const saved = normalize(remote);
        if (same(base, saved)) return;
        base = saved;
        doc = normalize(saved);
        ackGen++;
        return true;
      },
      useSaved(error) {
        if (inFlight || conflict !== error || !Array.isArray(error.current?.spreads)) return;
        base = normalize(error.current);
        doc = normalize(base);
        ackGen++;
        dirty = false;
        sent = sentBase = conflict = null;
        tableView.reset();
        renderStage();
      },
    };
    return self;
  })();

  function takeRemoteSpreads(remote, stamp, writes) {
    if (writes < (state.spreadWrites ?? -1)) return;
    if (!Array.isArray(remote?.spreads) || !spreads.canTake(stamp)) {
      state.spreadsNeedsSync = true;
      return;
    }
    const changed = spreads.take(remote, stamp);
    state.spreadsNeedsSync = false;
    state.spreadWrites = writes;
    return changed;
  }

  // ------------------------------------------------------------------- ask
  // `Ask the box` (S16, #116; design §9.5): one question becomes one unsaved Spread proposal —
  // the Cards the box can justify, each with its reason. They lie on a temporary Table: the held
  // Card is squared up and lifted, the others keep the reasons beside them. Keep saves one ordinary
  // Spread through the same `/api/spreads` path as every other Spread; Cancel puts the previous
  // Spread back. A failed question and a cancelled proposal write nothing, and before Keep each
  // proposed endpoint is re-read so a changed or vanished Card is a visible choice, never a silent
  // substitution.

  /** Ask for the question, unless the reader typed one after the command. */
  function askQuestionDialog(initial) {
    return new Promise((resolve) => {
      const input = h('input', {
        value: initial || '', maxlength: '512', autocomplete: 'off', spellcheck: 'false',
        'aria-label': 'What do you want to ask the box?',
      });
      const ask = h('button', { class: 'btn primary', text: 'Ask' });
      const cancel = h('button', { class: 'btn', text: 'Cancel' });
      const msg = h('span', { class: 'ask-msg' });
      const close = openOverlay(h('div', { class: 'sheet-dlg narrow', role: 'dialog', 'aria-label': 'Ask the box' },
        h('div', { class: 'dlg-head' }, h('h3', { text: 'Ask the box' })),
        h('div', { class: 'confirm-body field' },
          h('p', { text: 'Ask what you want to know. The box proposes the cards it can justify, with the reason for each, on a temporary Table — nothing is saved until you Keep.' }),
          input,
          msg),
        h('div', { class: 'dlg-foot' }, h('span', { class: 'msg' }), cancel, ask),
      ));
      const submit = () => {
        const checked = ZtAsk.askQuestion(input.value);
        if (!checked.ok) {
          msg.textContent = checked.error;
          msg.className = 'ask-msg err';
          input.focus();
          return;
        }
        close();
        resolve(checked.question);
      };
      input.addEventListener('keydown', (event) => {
        if (event.key === 'Enter') { event.preventDefault(); submit(); }
        if (event.key === 'Escape') { event.preventDefault(); event.stopPropagation(); close(); resolve(null); }
      });
      ask.addEventListener('click', submit);
      cancel.addEventListener('click', () => { close(); resolve(null); });
      input.focus();
      input.select();
    });
  }

  /** The question's own Table: the reasons, the sparse/truncated news, and Keep/Cancel. */
  function renderAskBar() {
    const bar = $('#ask-bar');
    const preview = spreads.now();
    const on = spreads.previewing() && !!preview;
    bar.hidden = !on;
    if (!on) return;
    const terms = preview.matched_terms.length
      ? `matched ${preview.matched_terms.join(' · ')}`
      : 'no accepted term matched';
    const ambiguous = preview.ambiguous_terms.length ? ` · ${preview.ambiguous_terms.join(' / ')} has several senses` : '';
    $('#ask-q').textContent = preview.question;
    $('#ask-q').title = preview.question;
    $('#ask-terms').textContent = terms + ambiguous;
    $('#ask-terms').title = terms + ambiguous;
    const notes = [];
    if (preview.fallback) notes.push('low confidence: these share character bigrams with the question');
    if (preview.sparse) notes.push('sparse: fewer than five cards are justified');
    if (preview.truncated) notes.push('bounded: the walk stopped at its limit, so this is not the whole box');
    if (!preview.cards.length) notes.push('nothing to keep; ask differently');
    $('#ask-note').textContent = notes.join(' · ');
    $('#ask-note').title = notes.join('\n');
    $('#ask-note').hidden = !notes.length;
    $('#ask-keep').disabled = !preview.cards.length;
    $('#ask-keep').title = preview.cards.length
      ? 'Keep: save these cards as a new Spread (y)'
      : 'Nothing was justified; there is nothing to keep';
  }

  /** Ask one question and show its proposal on the temporary Table. A failed question writes nothing. */
  async function askBox(asked) {
    if (notInPortable('Ask the box')) return;
    if (!ZtFeatures.allows(state.features, 'ask')) throw new Error(ZtFeatures.offNote('ask'));
    let question = asked == null ? '' : String(asked).trim();
    if (!question) {
      question = await askQuestionDialog('');
      if (!question) return;
    }
    const checked = ZtAsk.askQuestion(question);
    if (!checked.ok) throw new Error(checked.error);
    let proposal;
    try {
      proposal = await api('ask', { question: checked.question });
    } catch (error) {
      toast(`the question could not be answered: ${error.message || error}`, 'err');
      return;
    }
    spreads.begin(ZtAsk.askPreview(proposal));
    tableView.reset();
    setMode('table');
    setTimeout(() => tableView.fit(true), 80);
  }

  /** Cancel the proposal: the Spread the reader had is still the saved document. */
  function cancelAskSpread() {
    if (!spreads.previewing()) return;
    spreads.end();
    tableView.reset();
    renderStage();
    toast('the proposal is gone; the previous Spread is back on the Table');
  }

  /** The changed or vanished Cards of a proposal, as the reader must see them before Keep. */
  function askChangedDialog(changed) {
    return new Promise((resolve) => {
      const rows = [
        ...changed.changed.map((card) => h('li', {},
          h('span', { class: 'addr', text: card.at }), ' ',
          h('span', { class: 'then', text: card.then || '(untitled)' }), ' → ',
          h('span', { class: 'now', text: card.now || '(untitled)' }))),
        ...changed.missing.map((card) => h('li', {},
          h('span', { class: 'addr', text: card.at }), ' ',
          h('span', { class: 'then', text: card.then || '(untitled)' }), h('span', { class: 'gone', text: ' — gone' }))),
      ];
      const keep = h('button', { class: 'btn primary', text: changed.missing.length ? 'Keep the rest' : 'Keep anyway' });
      const back = h('button', { class: 'btn', text: 'Back to the Table' });
      const close = openOverlay(h('div', { class: 'sheet-dlg narrow', role: 'dialog', 'aria-label': 'The proposed cards changed' },
        h('div', { class: 'dlg-head' }, h('h3', { text: 'The cards changed since the question' })),
        h('div', { class: 'confirm-body' },
          h('p', { text: 'The question answered with these cards, but they are not what they were. Keep saves them as they are now; a card that is gone leaves the Spread. Nothing is saved until you choose.' }),
          h('ul', { class: 'ask-changed' }, rows)),
        h('div', { class: 'dlg-foot' }, h('span', { class: 'msg' }), back, keep),
      ));
      // Esc is the way back, as in every other dialog: it never keeps anything. It stops here, so
      // the page's own Esc (closing a pull-out or the cabinet) does not also fire as the dialog goes.
      const onKey = (event) => {
        if (event.key !== 'Escape') return;
        event.preventDefault();
        event.stopPropagation();
        finish(false);
      };
      const finish = (value) => {
        document.removeEventListener('keydown', onKey, true);
        close();
        resolve(value);
      };
      document.addEventListener('keydown', onKey, true);
      keep.addEventListener('click', () => finish(true));
      back.addEventListener('click', () => finish(false));
      back.focus();
    });
  }

  /**
   * Keep the proposal as one ordinary named Spread. Just before the existing save path runs, every
   * proposed endpoint is read again: an authored fingerprint that moved (or a Card that is gone)
   * is shown with its fresh context, and only the reader's visible choice keeps it.
   */
  async function keepAskSpread() {
    if (!spreads.previewing()) throw new Error('there is no proposal to keep; use ask first');
    const preview = spreads.now();
    if (!preview.cards.length) throw new Error('the question found no card to keep; cancel it and ask differently');
    const fresh = {};
    await Promise.all(preview.cards.map(async (card) => {
      try {
        fresh[card.at] = await api('card?at=' + enc(card.at));
      } catch {
        fresh[card.at] = { error: true };
      }
    }));
    let keep = preview;
    const changed = ZtAsk.askChanged(preview, fresh);
    if (changed.changed.length || changed.missing.length) {
      // Show the fresh context: the changed Cards, and the Table of what still stands.
      await refresh();
      if (!(await askChangedDialog(changed))) return;
      keep = ZtAsk.askWithout(preview, changed.missing.map((card) => card.at));
      if (!keep.cards.length) throw new Error('every proposed card is gone; ask again');
    }
    const kept = ZtAsk.askKeep(spreads.doc, keep, spreads.newId());
    try {
      await spreads.adopt(kept);
    } catch (error) {
      // The archive did not take the document: the Spread stays on the Table and a later Table
      // change saves it again, but the reader is not told it was kept.
      renderStage();
      if (error.code === 'spread_conflict') fail(error);
      else toast(`the Spread is on the Table but the archive did not save it yet: ${error.message || error}`, 'err');
      return;
    }
    tableView.reset();
    renderStage();
    const keptSpread = spreads.now();
    toast(`kept “${keptSpread.name || 'Spread'}” · ${spreads.cards().length} card${spreads.cards().length === 1 ? '' : 's'}`);
  }

  function renderTableCount() {
    const count = spreads.cards().length;
    const badge = $('#table-count');
    badge.hidden = !count;
    badge.textContent = String(count);
    $('#spread-name').textContent = spreads.now()?.name || 'Spread';
    // Only the Reader's Table button changes; re-rendering the Reader would lose its scroll.
    const button = $('#reader .table-btn');
    if (button && state.card) {
      const on = spreads.has(state.card.address);
      button.firstChild.textContent = on ? 'On the Table ✓' : 'To the Table';
      button.title = on ? 'Put it back in the box' : 'Lay it on the Table beside the cards you are gathering (P: with every card it relates to)';
    }
  }

  function hydrateSpreads(all = false) {
    const addresses = all ? spreads.doc.spreads.flatMap((spread) => spread.cards.map((card) => card.at)) : [];
    addresses.push(...spreads.cards().map((card) => card.at));
    if (state.mode === 'table' && state.card && spreads.has(state.card.address) && !spreads.previewing()) {
      addresses.push(...relatedTo(state.card.address));
      const card = state.card;
      if (needsReach(card)) {
        readReach(card).then(() => {
          if (state.mode === 'table' && state.card === card && spreads.has(card.address)) renderStage();
        }).catch(fail);
      }
    }
    const missing = addresses.filter((at) => needsSummary(at) && !resolvingNodes.has(at));
    if (!missing.length) return;
    hydrateNodes(missing).then((changed) => {
      if (!changed) return;
      if (state.mode === 'table') renderStage();
      else renderTableCount();
    }).catch(fail);
  }

  function relatedRows(index, address) {
    const indices = new Set([...preparedTrees.values()].map((entry) => entry[index]));
    if (state.prepared?.generation === archiveReadGeneration) indices.add(state.prepared[index]);
    return [...indices].flatMap((rows) => rows.get(address) || []);
  }

  const reachReads = new WeakMap();
  const fullReach = new WeakMap();
  function needsReach(card) {
    return card && !reachReads.has(card) && (referredCount(card) > (referredBy(card)?.length || 0)
      || (state.termEdges && termUseCount(card) > termUses(card).length));
  }

  function readReach(card) {
    if (!reachReads.has(card)) {
      const read = cardWith(card, 'inbound').then((full) => {
        if (sameContentRevision(full, contentRevisionOf(card)) && full.card_id === card.card_id) fullReach.set(card, full);
        else reachReads.delete(card);
      }).catch((error) => { reachReads.delete(card); throw error; });
      reachReads.set(card, read);
    }
    return reachReads.get(card);
  }

  function incomingTo(address, term = false) {
    const local = relatedRows(term ? 'termInboundOf' : 'inboundOf', address);
    const card = state.card?.address === address ? fullReach.get(state.card) || state.card : null;
    const links = card ? (term ? termUses(card) : referredBy(card)) || [] : [];
    return new Set([...local, ...links.map((link) => link.address)]);
  }

  function childrenAt(address) {
    const children = new Map(relatedRows('childrenOf', address).map((node) => [node.address, node]));
    if (state.card?.address === address) {
      const add = (child, edge) => {
        if (child?.address && !children.has(child.address)) children.set(child.address, { ...child, edge });
      };
      add(state.card.direct, 'direct');
      for (const child of state.card.sides || []) add(child, 'side');
    }
    return children.values();
  }

  /** Cards the open Card relates to: what it links, what links it, and its place in its tree. */
  function relatedTo(address) {
    const node = state.byAddress.get(address);
    // A Term use relates two Cards only while Term edges are shown (S16, #158).
    const split = edgesOf(address);
    const related = new Set([...split.links, ...split.terms]);
    for (const source of incomingTo(address)) related.add(source);
    if (state.termEdges) for (const source of incomingTo(address, true)) related.add(source);
    if (node && node.edge !== 'root' && node.parent) related.add(node.parent);
    for (const child of childrenAt(address)) related.add(child.address);
    related.delete(address);
    return related;
  }

  /**
   * Lay Cards on the Table. Each lies in the nearest free place beside `near` (a Card on the
   * Table), else beside the Card held, else in the middle of the view. `from` is where a Card
   * comes from on the Table plane, so it slides out from there.
   */
  function pull(addresses, { near, from } = {}) {
    if (spreads.previewing()) {
      throw new Error('the Table holds a question’s proposal: Keep or Cancel it before laying other cards');
    }
    const spread = spreads.ensure();
    const lying = new Map(spread.cards.map((card) => [card.at, card]));
    const size = ZtLayout.TABLE;
    const anchorCard = lying.get(near) || lying.get(state.pointer) || spread.cards[spread.cards.length - 1];
    const want = anchorCard ? { x: anchorCard.x + size.w + size.gap, y: anchorCard.y } : tableView.middle();
    const added = [];
    for (const address of addresses) {
      if (!address || missingNodes.has(address) && !lookupNode(address) || lying.has(address)) continue;
      const rects = spread.cards.map((card) => ({ x: card.x, y: card.y, w: size.w, h: size.h }));
      const spot = ZtLayout.freeSpot(rects, want, size);
      const card = { at: address, x: spot.x, y: spot.y };
      spread.cards.push(card);
      lying.set(address, card);
      if (from) tableView.arriveFrom(address, from);
      added.push(address);
    }
    if (added.length) spreads.changed();
    return added;
  }

  function putBack(address) {
    if (spreads.previewing()) {
      throw new Error('the proposal is a temporary Table: Keep or Cancel it to change the Spread');
    }
    const spread = spreads.now();
    if (!spread) return;
    const at = spread.cards.findIndex((card) => card.at === address);
    if (at < 0) return;
    spread.cards.splice(at, 1);
    spreads.changed();
  }

  /** `p`: lay a Card on the Table, or put it back in the box. */
  function toggleTable(address) {
    if (!address) throw new Error('p needs a Card; open one first');
    if (spreads.previewing()) {
      throw new Error('the Table holds a question’s proposal: Keep or Cancel it before changing the Spread');
    }
    if (spreads.has(address)) {
      putBack(address);
      toast(`${address} is back in the box`);
    } else {
      pull([address]);
      toast(`${address} lies on the Table · ${spreads.cards().length} card${spreads.cards().length === 1 ? '' : 's'}`);
    }
    renderStage();
  }

  /** `P`: lay a Card on the Table with every Card it relates to, gathered around it. */
  async function spreadAround(address) {
    if (!address) throw new Error('P needs a Card; open one first');
    const card = state.card;
    if (needsReach(card) || reachReads.has(card)) await readReach(card);
    if (state.card !== card || actionSubject().kind === 'pending') return;
    pull([address]);
    const added = pull([...relatedTo(address)], { near: address });
    tableView.arrange('gather', address, added);
    setMode('table');
    setTimeout(() => tableView.fit(), 160);
  }

  /**
   * File the Table as a Card: a Spread kept from a question becomes one agent Hub Card draft
   * (S17, #118, design §9.6), and any other Spread becomes the list Card this command always wrote.
   * Neither writes anything here: the hub draft needs its own Save in the desk, and Cancel leaves
   * no Card behind.
   */
  async function fileSpread() {
    if (spreads.previewing()) {
      throw new Error('a question’s proposal is not a saved Spread yet: Keep it, then file it as a card');
    }
    const cards = spreads.cards();
    if (!cards.length) throw new Error('the Table is empty: lay some cards on it first');
    const spread = spreads.now();
    if (spread && spread.question) return fileAskSpread(spread, cards);
    if (!state.card) throw new Error('open the card to file the new card after, then try again');
    const order = ZtLayout.readingOrder(cards.map((card) => card.at), (at) => state.byAddress.get(at)?.links || []);
    const body = order.map((at) => `- [[${at}]] ${state.byAddress.get(at)?.title || ''}`.trimEnd()).join('\n');
    const kind = state.card.context === 'regular' ? 'side' : 'direct';
    await newCard(kind, '', { title: spread?.name || '', body, onTable: true });
  }

  /**
   * The reasons one kept question's answer gave its Cards, by address (S17, #118, S17-AC01). The
   * reasons are transient page state while the answer is on the Table, so a Spread kept in an
   * earlier session reads its own question again — a read that writes nothing. A failed read
   * leaves the drafted lines without reasons, which the precheck then reports.
   */
  async function askReasons(question, addresses) {
    const wanted = new Set(addresses);
    // Ask turned off: the draft keeps its lines without reasons and the precheck reports them.
    if (!ZtFeatures.allows(state.features, 'ask')) return {};
    try {
      const proposal = await api('ask', { question });
      const reasons = {};
      for (const card of proposal.cards || []) {
        if (wanted.has(card.at) && card.reason) reasons[card.at] = card.reason;
      }
      return reasons;
    } catch {
      return {};
    }
  }

  /**
   * File a Spread kept from a question as an agent Hub Card draft (S17, #118). The plan comes from
   * `POST /api/hub/draft`, which reads the archive and writes nothing: it names where the draft is
   * filed and at what level, the Markdown that opens the desk — the question, the Spread's Links,
   * and the reason the answer gave each — and every legal destination. The desk's own Save writes
   * the Card; Cancel writes nothing.
   */
  async function fileAskSpread(spread, cards) {
    const addresses = cards.map((card) => card.at);
    const reasons = await askReasons(spread.question, addresses);
    let plan;
    try {
      plan = await api('hub/draft', { cards: addresses, question: spread.question, title: spread.name, reasons });
    } catch (error) {
      toast(`the hub draft could not be made: ${error.message || error}`, 'err');
      return;
    }
    const hub = {
      level: plan.level,
      destination: plan.destination,
      choices: plan.choices || [],
      missing: plan.missing,
      note: plan.note,
      check: (text, level, how, at) => api('hub/check', { text, level, how, at }),
    };
    // The hub is filed with the one existing write route: a create as a side successor of the
    // destination, or an edit of the hub a rewrite started from, guarded by its own text.
    const address = await openEditor({
      heading: `Hub draft · ${spread.name || 'Spread'} · agent workspace`,
      initial: plan.draft.text,
      cardType: 'hub',
      hub,
      save: async (text) => {
        const placement = hub.chosen;
        if (!placement || !placement.at) throw new Error('choose where the hub is filed first');
        if (placement.how === 'edit') {
          const saved = await api('edit', { at: placement.at, text, base: placement.base });
          return keep(saved);
        }
        const saved = await api('create', { kind: 'side', at: placement.at, text, type: 'hub', level: placement.level });
        return keep(saved);
      },
    });
    if (!address) return;
    await afterChange(address, `filed the hub draft as ${address}`);
  }

  function showSpreads() {
    if (spreads.previewing()) { toast('the Table holds a question’s proposal: Keep or Cancel it first', 'err'); return; }
    const doc = spreads.doc;
    const open = (id, close) => {
      const live = spreads.doc;
      if (!live.spreads.some((s) => s.id === id)) return;
      live.current = id;
      spreads.changed();
      close();
      tableView.reset();
      setMode('table');
    };
    listDialog(`Spreads · ${doc.spreads.length}`, (close) => [
      doc.spreads.length ? h('div', { class: 'spread-list' }, doc.spreads.map((spread) => h('div', { class: 'spread-row' + (spread.id === doc.current ? ' on' : '') },
        h('button', { class: 'spread-open', onclick: () => open(spread.id, close), title: 'Lay this spread on the Table' },
          h('span', { class: 't', text: spread.name || 'Untitled' }),
          h('span', { class: 'n', text: `${spread.cards.length} card${spread.cards.length === 1 ? '' : 's'}` })),
        h('button', { class: 'mini-btn', text: 'Rename', onclick: async () => {
          const id = spread.id;
          close();
          const name = await promptValue('Rename spread', 'Name:', spread.name);
          const live = spreads.doc.spreads.find((s) => s.id === id);
          if (name && live) { live.name = name; spreads.changed(); renderStage(); }
        } }),
        h('button', { class: 'mini-btn danger', text: 'Remove', onclick: () => {
          const id = spread.id;
          if (!window.confirm(`Remove the spread “${spread.name}”? Its cards stay filed in the slip-box.`)) return;
          const live = spreads.doc;
          const index = live.spreads.findIndex((s) => s.id === id);
          if (index < 0) return;
          live.spreads.splice(index, 1);
          if (live.current === id) live.current = live.spreads[0]?.id || null;
          spreads.changed();
          close();
          tableView.reset();
          renderStage();
        } }),
      ))) : h('p', { text: 'No spreads yet.' }),
      h('div', { class: 'actions' }, actionButton('New spread', null, async () => {
        close();
        const name = await promptValue('New spread', 'Name — what the cards on it are about:', `Spread ${spreads.doc.spreads.length + 1}`);
        if (name === null) return;
        spreads.create(name || `Spread ${spreads.doc.spreads.length + 1}`);
        tableView.reset();
        setMode('table');
      }, { primary: true })),
      h('p', { class: 'hint', text: 'A spread is a set of cards laid out together. It changes no card and survives restarts; “File as card” writes it into the slip-box as a card that lists them.' }),
    ]);
  }

  // ------------------------------------------------------------------ table
  // The Table is where a reader builds a set of related Cards, wherever each is filed. It
  // follows the desk: Cards lie at a slight angle where they were put down; the Card held is
  // squared up, lifted, and on top; the Cards it relates to keep their ink and their threads;
  // the rest recede. Its unlaid neighbours wait within reach, tucked under its edge, one click
  // from the Table. A Card picked up tilts with the hand, settles when laid down, and goes
  // back in the box when dropped there.
  const tableView = (() => {
    const els = new Map();
    const arrivals = new Map(); // address -> where on the plane a Card slides in from
    const cam = camera.table;
    const size = ZtLayout.TABLE;
    let shown = null;           // the Spread last laid out, by id
    let lastFocus = null;
    let hovered = null;
    let drag = null;
    let reachOpen = false;
    let questionOpen = false;   // the kept question's slip shows every line
    const QUESTION_GAP = 14;    // between the question slip and the top row of cards
    const QUESTION_WIDTH = 640; // a readable line, however wide the Spread lies
    let current = { cards: [], focus: null, near: new Set() };

    /** A Card's angle at rest: a few degrees either way, the same every time. */
    const restAngle = (address) => {
      let hash = 7;
      for (const ch of address) hash = (hash * 31 + ch.charCodeAt(0)) >>> 0;
      return ((hash % 1000) / 1000) * 3.4 - 1.7;
    };
    const place = (el, card, angle) => {
      el.style.transform = `translate(${card.x}px, ${card.y}px) rotate(${angle}deg)`;
    };
    const rectOf = (card) => ({ x: card.x, y: card.y, w: size.w, h: size.h });

    function content(el, address) {
      const node = lookupNode(address) || { address, title: address };
      el.ztCardId = node?.card_id ?? null;
      const links = node.links?.length || 0;
      const appearance = cardAppearance(node);
      const signature = [el.ztCardId, node.title, node.type, node.facet, node.emphasis, node.level, node.form, node.excerpt, links, node.inbound, node.workspace, node.edge, node.kind, placesKey(placesOf(address), false)].join('\u0001');
      if (el.dataset.sig === signature) {
        if (el.dataset.appliedAppearanceSig !== appearanceSignature(appearance)) applyCardAppearance(el, appearance);
        return;
      }
      el.dataset.sig = signature;
      const stock = (node.edge === 'root' ? ['root', node.kind] : [])
        .concat(node.type && node.type !== 'idea' ? ['type-' + node.type, hubClass(node).trim()] : []).filter(Boolean);
      el.classList.remove(...(el.dataset.stock || '').split(' ').filter(Boolean));
      el.classList.add(...stock);
      el.dataset.stock = stock.join(' ');
      el.title = (node.title || address) + (node.excerpt ? '\n\n' + node.excerpt : '');
      el.replaceChildren(
        h('span', { class: 'top' },
          // Every coordinate of the Card, as on every card: home first, then its other places.
          placeRow(h('span', { class: 'addrs' }), address, {}, ({ list }) => placeLabels(list), ({ list }) =>
            applyCardAppearance(el, cardAppearance(node, { station: list.find((place) => place.home) }))),
          h('span', { class: 'badges' },
            typeStamp(node.type, null, node.facet, node.emphasis, node.level, node.form),
            node.workspace === 'agent' ? h('span', { class: 'ws-tag agent', text: 'agent' }) : null)),
        h('span', { class: 't' + (node.title ? '' : ' untitled') }, node.title ? titleNodes(node.title) : 'untitled'),
        node.excerpt ? h('span', { class: 'x' }, titleNodes(node.excerpt)) : null,
        h('span', { class: 'foot' },
          node.inbound ? h('span', { title: `Linked from ${node.inbound} card${node.inbound === 1 ? '' : 's'}`, text: '←' + node.inbound }) : null,
          links ? h('span', { title: `Links to ${links} card${links === 1 ? '' : 's'}`, text: '→' + links }) : null),
        h('button', {
          class: 'put-back', title: 'Put it back in the box', 'aria-label': `Put ${address} back in the box`,
          onpointerdown: (event) => event.stopPropagation(),
          onclick: (event) => { event.stopPropagation(); sendToBox(address); },
        }, '↩'),
      );
      applyCardAppearance(el, appearance, true);
    }

    function make(address) {
      const el = h('div', {
        class: 'tcard',
        dataset: { address }, role: 'button', tabindex: '0',
      });
      el.addEventListener('pointerdown', (event) => grab(event, address, el));
      el.addEventListener('pointerenter', () => { if (!drag) { hovered = address; paintThreads(); } });
      el.addEventListener('pointerleave', () => { if (hovered === address) { hovered = null; paintThreads(); } });
      el.addEventListener('keydown', (event) => { if (event.key === 'Enter') go(address); });
      wireCardStyle(el, () => ({ at: address, cardId: el.ztCardId ?? lookupNode(address)?.card_id ?? null }));
      return el;
    }

    /** A Card comes onto the Table: from where it was (a slip within reach), else dealt from above. */
    function enter(el, card, index) {
      const from = arrivals.get(card.at);
      arrivals.delete(card.at);
      el.classList.add('arriving');
      if (from) el.style.transform = `translate(${from.x}px, ${from.y}px) rotate(${from.angle || 0}deg) scale(.86)`;
      else el.style.transform = `translate(${card.x - 26}px, ${card.y - 54}px) rotate(${restAngle(card.at) - 7}deg) scale(1.06)`;
      el.style.transitionDelay = Math.min(index, 14) * 32 + 'ms';
      // Commit the starting place before moving on, so the move is a transition.
      void el.offsetWidth;
      el.classList.remove('arriving');
      place(el, card, card.at === current.focus ? 0 : restAngle(card.at));
      setTimeout(() => { el.style.transitionDelay = ''; }, 600);
    }

    function render() {
      const spread = spreads.now();
      if (!spread || shown !== spread.id) {
        for (const el of els.values()) el.remove();
        els.clear();
        lastFocus = null;
      }
      const fresh = !spread || shown !== spread.id;
      shown = spread ? spread.id : null;
      const cards = spreads.cards();
      // A question's proposal holds the answer's entry Card; an ordinary Spread holds the Pointer.
      const aimed = spreads.previewing() ? spreads.held() : state.pointer;
      const focus = aimed && cards.some((card) => card.at === aimed) ? aimed : null;
      const near = focus ? relatedTo(focus) : new Set();
      current = { cards, focus, near };
      if (focus !== lastFocus) reachOpen = false;
      const holder = $('#tcards');
      const keep = new Set();
      let entering = 0;
      cards.forEach((card, index) => {
        keep.add(card.at);
        let el = els.get(card.at);
        const isNew = !el;
        if (isNew) {
          el = make(card.at);
          els.set(card.at, el);
          holder.append(el);
        }
        content(el, card.at);
        // A proposed Card says why the box holds it, in the excerpt's place: the explanation is
        // what the reader is judging on the temporary Table.
        const proposed = spreads.previewing();
        el.classList.toggle('proposed', proposed);
        const why = proposed ? ZtAsk.askReason(spreads.now(), card.at) : '';
        let note = el.querySelector('.why');
        if (why) {
          if (!note) { note = h('span', { class: 'why' }); el.append(note); }
          if (note.textContent !== why) note.textContent = why;
        } else if (note) note.remove();
        el.classList.toggle('focus', card.at === focus);
        el.classList.toggle('near', near.has(card.at));
        el.classList.toggle('recede', !!focus && card.at !== focus && !near.has(card.at));
        // Paper lies in the order it was put down; the Card held lies on top of it all.
        el.style.zIndex = card.at === focus ? 900 : String(index + 1);
        if (isNew) enter(el, card, fresh ? index : entering++);
        else if (!drag || drag.at !== card.at) place(el, card, card.at === focus ? 0 : restAngle(card.at));
      });
      for (const [address, el] of els) {
        if (keep.has(address)) continue;
        els.delete(address);
        leave(el);
      }
      paintQuestion(cards);
      paintThreads();
      renderReach();
      renderHand();
      const empty = $('#table-empty');
      empty.hidden = cards.length > 0;
      if (!cards.length) renderEmpty(empty);
      if (fresh) fit(false);
      else if (focus && focus !== lastFocus) keepInView(focus);
      lastFocus = focus;
      applyCamera();
      return cards.length;
    }

    /**
     * A Spread kept from a question keeps that whole question on the Table (S24, #120; CONTEXT
     * "Spread"): a pencilled slip at the head of its cards, on the Table plane, so it moves with
     * them and grows upward from above the top row instead of covering one. It is a heading, not a
     * card — no stock, faint ink — so the held Card keeps the eye. A long question folds to three
     * lines and the slip unfolds it; a proposal still names its question in the ask bar instead.
     */
    function paintQuestion(cards) {
      const slip = $('#spread-question');
      const spread = spreads.now();
      const question = !spreads.previewing() && cards.length && spread && spread.question ? spread.question : '';
      if (!question) {
        slip.hidden = true;
        slip.dataset.q = '';
        return;
      }
      if (slip.dataset.q !== question) {
        slip.dataset.q = question;
        questionOpen = false;
        $('#spread-question-text').textContent = question;
        slip.title = question;
        // The question settles onto the Table as the Spread is kept or opened.
        slip.classList.remove('settling');
        void slip.offsetWidth;
        slip.classList.add('settling');
      }
      const xs = cards.map((card) => card.x);
      const left = Math.min(...xs);
      const span = Math.max(...xs) + size.w - left;
      slip.hidden = false;
      slip.style.left = left + 'px';
      slip.style.top = (Math.min(...cards.map((card) => card.y)) - QUESTION_GAP) + 'px';
      slip.style.width = Math.min(Math.max(span, size.w * 2 + size.gap), QUESTION_WIDTH) + 'px';
      slip.classList.toggle('open', questionOpen);
      slip.setAttribute('aria-expanded', String(questionOpen));
    }

    /** The room the question slip takes above the cards, in Table units (0 when none shows). */
    function questionRoom() {
      const slip = $('#spread-question');
      return slip.hidden ? 0 : slip.offsetHeight + QUESTION_GAP;
    }

    $('#spread-question').addEventListener('click', () => {
      questionOpen = !questionOpen;
      paintQuestion(spreads.cards());
    });

    /** A Card put back slides toward the box and drops into it. */
    function leave(el) {
      const box = $('#table-box').getBoundingClientRect();
      const view = $('#viewport').getBoundingClientRect();
      const x = (box.left + box.width / 2 - view.left - cam.x) / cam.k - size.w / 2;
      const y = (box.top - view.top - cam.y) / cam.k;
      el.classList.add('leaving');
      el.style.transform = `translate(${x}px, ${y}px) rotate(-4deg) scale(.42)`;
      setTimeout(() => el.remove(), 460);
    }

    function sendToBox(address) {
      if (spreads.previewing()) {
        toast('the proposal is a temporary Table: Keep or Cancel it to change the Spread', 'err');
        return;
      }
      $('#table-box').classList.add('open');
      putBack(address);
      renderStage();
      setTimeout(() => $('#table-box').classList.remove('open'), 520);
    }

    function paintThreads() {
      const layer = $('#threads');
      const { cards, focus } = current;
      const lying = new Map(cards.map((card) => [card.at, card]));
      const groups = [];
      for (const card of cards) {
        const node = state.byAddress.get(card.at);
        const split = edgesOf(card.at);
        // Ordinary threads first; a Term use is a thread only while Term edges are shown (S16, #158),
        // dotted pencil and named `term`, sagging the other way when an ordinary thread joins the same pair.
        const strings = [
          ...split.links.map((target) => ({ target, term: false })),
          ...split.terms.map((target) => ({ target, term: true })),
        ];
        for (const { target, term } of strings) {
          if (target === card.at || !lying.has(target)) continue;
          const kind = term ? 'term' : (node.kinds && node.kinds[target]) || 'refers';
          const hot = !!focus && (card.at === focus || target === focus);
          const warm = !hot && !!hovered && (card.at === hovered || target === hovered);
          const reverse = edgesOf(target);
          const back = (term ? reverse.terms : reverse.links).includes(card.at) && card.at > target;
          const geometry = ZtLayout.thread(rectOf(card), rectOf(lying.get(target)), term && split.links.includes(target) ? !back : back);
          const group = svg('g', { class: 'thread kind-' + kind + (hot ? ' hot' : warm ? ' warm' : focus ? ' faint' : '') });
          const label = svg('title', {});
          label.textContent = term ? `${card.at} uses the term ${target}` : `${card.at} ${KINDS[kind] ? KINDS[kind].fwd : 'refers to'} ${target}`;
          const tip = geometry.end;
          const a = geometry.angle;
          // A Term thread ends in a pencil dot, not an arrow: its shape, not only its ink, says what it is.
          const arrow = term
            ? `M ${tip.x - 2.6} ${tip.y} a 2.6 2.6 0 1 0 5.2 0 a 2.6 2.6 0 1 0 -5.2 0`
            : `M ${tip.x - 8 * Math.cos(a - 0.45)} ${tip.y - 8 * Math.sin(a - 0.45)} L ${tip.x} ${tip.y} L ${tip.x - 8 * Math.cos(a + 0.45)} ${tip.y - 8 * Math.sin(a + 0.45)}`;
          group.append(label, svg('path', { d: geometry.d, class: 'line' }), svg('path', { d: arrow, class: 'tip' }));
          if ((hot || warm) && (term || (kind !== 'refers' && KINDS[kind]))) {
            const word = svg('text', { x: geometry.mid.x, y: geometry.mid.y, class: 'word' });
            word.textContent = term ? 'term' : KINDS[kind].fwd;
            group.append(word);
          }
          groups.push([hot ? 2 : warm ? 1 : 0, group]);
        }
      }
      groups.sort((a, b) => a[0] - b[0]);
      layer.replaceChildren(...groups.map(([, group]) => group));
    }

    /** The Card held's neighbours not yet on the Table: kinded Links first, then plain ones, then its tree. */
    function candidates(focus) {
      const node = state.byAddress.get(focus);
      const list = [];
      const seen = new Set([focus]);
      const add = (at, way, label) => {
        if (seen.has(at) || !state.byAddress.has(at) || spreads.has(at)) return;
        seen.add(at);
        list.push({ at, way, label });
      };
      const kindOfLink = (from, to) => state.byAddress.get(from)?.kinds?.[to];
      const sources = incomingTo(focus);
      // A Card reached only by a Term use is within reach only while Term edges are shown (S16, #158).
      const split = edgesOf(focus);
      for (const target of split.links) { const k = kindOfLink(focus, target); if (k && KINDS[k]) add(target, 'out', KINDS[k].fwd); }
      for (const source of sources) { const k = kindOfLink(source, focus); if (k && KINDS[k]) add(source, 'in', KINDS[k].back); }
      for (const target of split.links) add(target, 'out', 'links to');
      for (const source of sources) add(source, 'in', 'linked from');
      for (const target of split.terms) add(target, 'out', 'uses the term');
      if (state.termEdges) for (const source of incomingTo(focus, true)) add(source, 'in', 'term used by');
      if (node?.edge !== 'root' && node?.parent) add(node.parent, 'tree', 'filed after');
      for (const child of childrenAt(focus)) add(child.address, 'tree', child.edge === 'side' ? 'branches to' : 'continued by');
      return list;
    }

    /**
     * Where the slips within reach lie: in the nearest gap beside the card held, right before
     * left, so they never cover a card on the Table; if no gap is near, against its right edge.
     */
    function reachOrigin(count, extra = 0) {
      const card = current.cards.find((item) => item.at === current.focus);
      if (!card) return null;
      const box = { w: 250, h: 24 + Math.min(count, 6) * 41 + (count > 6 ? 24 : 0) + extra, gap: 14 };
      const rects = current.cards.map((item) => ({ ...rectOf(item), w: size.w * (item.at === current.focus ? 1.07 : 1) }));
      const right = { x: card.x + size.w * 1.04 + 14, y: card.y + 6 };
      const spot = ZtLayout.freeSpot(rects, right, box);
      const far = Math.hypot(spot.x - right.x, spot.y - right.y) > size.w * 1.6;
      return far ? right : spot;
    }

    function renderReach() {
      const box = $('#reach');
      // A question's proposal is a closed set: no neighbour slips, no distant slot, nothing that
      // would offer to lay another Card beside it before the reader has kept or cancelled it.
      if (spreads.previewing()) { box.hidden = true; box.replaceChildren(); return; }
      const focus = current.focus;
      const list = focus ? candidates(focus) : [];
      // The distant Card shares the box: it is another way out of the same held Card, not a tray.
      const away = focus ? !!distantValue(focus) : false;
      if (!list.length && !away) { box.hidden = true; box.replaceChildren(); return; }
      const origin = reachOrigin(reachOpen ? list.length : Math.min(list.length, 7), away ? 104 : 0);
      box.hidden = false;
      box.style.transform = `translate(${origin.x}px, ${origin.y}px)`;
      const limit = reachOpen ? list.length : 6;
      const slip = (item, index) => h('button', {
        class: 'reach-slip way-' + item.way, style: `--i: ${index}`,
        title: `${item.label} ${item.at} — lay it on the Table`,
        onclick: (event) => {
          const top = event.currentTarget.offsetTop;
          pull([item.at], { near: focus, from: { x: origin.x, y: origin.y + top, angle: index % 2 ? 0.8 : -0.8 } });
          renderStage();
        },
      },
        h('span', { class: 'k', text: (item.way === 'in' ? '← ' : item.way === 'out' ? '→ ' : '') + item.label }),
        h('span', { class: 't' }, titleNodes(state.byAddress.get(item.at).title || item.at)),
        h('span', { class: 'addr', text: item.at }),
      );
      box.replaceChildren(
        h('div', { class: 'reach-head' },
          h('span', { text: list.length ? `Within reach · ${list.length}` : 'Within reach' }),
          list.length > 1 ? h('button', {
            class: 'reach-all', title: 'Lay every card within reach on the Table',
            onclick: () => {
              const added = pull(list.map((item) => item.at), { near: focus, from: { x: origin.x, y: origin.y } });
              arrange('gather', focus, added);
            },
          }, 'Lay all') : null),
        ...list.slice(0, limit).map(slip),
        ...(list.length > limit ? [h('button', { class: 'reach-more', onclick: () => { reachOpen = true; renderReach(); } }, `+${list.length - limit} more`)] : []),
      );
      // The slot sits under the slips, faint until the reader points at it or tabs into it.
      box.append(distantSlot('table'));
      paintDistant();
    }

    /** The Card being read but not on the Table is in the reader's hand, ready to lay down. */
    function renderHand() {
      const hand = $('#table-hand');
      const card = state.card;
      if (spreads.previewing() || !card || spreads.has(card.address)) { hand.hidden = true; return; }
      hand.hidden = false;
      hand.replaceChildren(
        h('span', { class: 'lbl', text: 'In hand' }),
        h('span', { class: 'addr', text: card.address }),
        h('span', { class: 't' }, titleNodes(card.title || '(untitled)')),
        h('span', { class: 'act' }, 'Lay it down', h('kbd', { text: 'p' })),
      );
      hand.onclick = () => {
        const from = middle();
        pull([card.address], { from: { x: from.x, y: from.y + 400 } });
        renderStage();
      };
    }

    function renderEmpty(empty) {
      if (spreads.previewing()) {
        empty.replaceChildren(
          h('h2', { text: 'The question found nothing to keep' }),
          h('p', { text: 'The box could not justify a card from this question. Cancel it, then ask again — naming the term you mean helps.' }),
          h('dl', {}, [['Cancel', 'put the previous Spread back on the Table']]
            .flatMap(([key, text]) => [h('dt', { text: key }), h('dd', { text })])),
        );
        return;
      }
      empty.replaceChildren(
        h('h2', { text: spreads.now() ? `${spreads.now().name} is empty` : 'An empty Table' }),
        h('p', { text: 'Pull related cards out of the box and lay them side by side, wherever each is filed.' }),
        h('dl', {}, [
          ['p', 'lay the card you are reading on the Table — or put it back'],
          ['P', 'lay it down with every card it relates to'],
          ['Shift-click', 'a card in the Map, or + on a search hit'],
          ['within reach', 'click the card you hold: its neighbours wait beside it'],
        ].flatMap(([key, text]) => [h('dt', { text: key }), h('dd', { text })])),
      );
    }

    // ---- the hand: pick up, carry, lay down
    function grab(event, address, el) {
      if (event.button !== 0 || event.target.closest('.put-back')) return;
      event.stopPropagation();
      const spreadId = spreads.now()?.id;
      const card = spreads.now()?.cards.find((item) => item.at === address);
      if (!card) return;
      const findSpread = () => {
        const liveSpread = spreads.doc.spreads.find((s) => s.id === spreadId) || spreads.now();
        return liveSpread?.id === spreadId ? liveSpread : null;
      };
      try { el.setPointerCapture(event.pointerId); } catch { /* a pointer the browser no longer tracks */ }
      const held = { at: address, sx: event.clientX, sy: event.clientY, ox: card.x, oy: card.y, moved: false, last: event.clientX, vx: 0, overBox: false };
      drag = held;
      const box = $('#table-box');
      const move = (e) => {
        if (e.pointerId !== event.pointerId || drag !== held) return;
        const liveSpread = findSpread();
        const liveCard = liveSpread?.cards.find((item) => item.at === address);
        if (!liveCard) return;
        if (!drag.moved) {
          if (Math.hypot(e.clientX - drag.sx, e.clientY - drag.sy) < 4) return;
          drag.moved = true;
          el.classList.add('held');
          el.style.zIndex = 1000;
          box.classList.add('open');
          $('#reach').classList.add('away');
        }
        drag.vx = drag.vx * 0.72 + (e.clientX - drag.last) * 0.28;
        drag.last = e.clientX;
        liveCard.x = drag.x = drag.ox + (e.clientX - drag.sx) / cam.k;
        liveCard.y = drag.y = drag.oy + (e.clientY - drag.sy) / cam.k;
        // The card swings with the hand that carries it.
        place(el, liveCard, Math.max(-9, Math.min(9, drag.vx * 0.9)));
        // Where the box stands once open (its layout box, without the slide), so a quick
        // throw lands in it too.
        const v = $('#viewport').getBoundingClientRect();
        const left = v.left + box.offsetLeft; const top = v.top + box.offsetTop;
        drag.overBox = e.clientX >= left - 10 && e.clientX <= left + box.offsetWidth + 10 && e.clientY >= top - 20;
        box.classList.toggle('over', drag.overBox);
        el.classList.toggle('to-box', drag.overBox);
        if (liveSpread === spreads.now()) {
          current.cards = spreads.cards();
          paintThreads();
        }
      };
      const up = (e) => {
        if (e.pointerId !== event.pointerId) return;
        el.removeEventListener('pointermove', move);
        el.removeEventListener('pointerup', up);
        el.removeEventListener('pointercancel', up);
        el.removeEventListener('lostpointercapture', up);
        if (drag !== held) return;
        drag = null;
        box.classList.remove('open', 'over');
        $('#reach').classList.remove('away');
        el.classList.remove('held', 'to-box');
        const liveSpread = findSpread();
        const index = liveSpread?.cards.findIndex((item) => item.at === address) ?? -1;
        if (index < 0) { render(); return; }
        if (!held.moved) { if (e.type === 'pointerup') go(address); return; }
        if (held.overBox && liveSpread === spreads.now()) { sendToBox(address); return; }
        // The card laid down last lies on top.
        const [liveCard] = liveSpread.cards.splice(index, 1);
        liveCard.x = held.x;
        liveCard.y = held.y;
        liveSpread.cards.push(liveCard);
        spreads.changed();
        render();
      };
      el.addEventListener('pointermove', move);
      el.addEventListener('pointerup', up);
      el.addEventListener('pointercancel', up);
      el.addEventListener('lostpointercapture', up);
    }

    // ---- camera
    let cameraFrame = 0;
    function glideCamera(target, ms) {
      const id = ++cameraFrame;
      if (document.hidden) { Object.assign(cam, target); applyCamera(); return; }
      const from = { ...cam };
      const t0 = performance.now();
      const step = (now) => {
        if (id !== cameraFrame) return;
        const t = ms <= 0 || reduceMotion() ? 1 : Math.min(1, (now - t0) / ms);
        const e = 1 - Math.pow(1 - t, 3);
        cam.x = from.x + (target.x - from.x) * e;
        cam.y = from.y + (target.y - from.y) * e;
        cam.k = from.k + (target.k - from.k) * e;
        applyCamera();
        if (t < 1) requestAnimationFrame(step);
      };
      requestAnimationFrame(step);
    }

    const STAGE_TOP = 62;
    // Below this scale a card's title is hard to read; the Table only goes there when asked.
    const LEGIBLE = 0.72;
    const reachWidth = () => (current.focus && !$('#reach').hidden ? 270 : 0);

    /**
     * Frame the Table. Asked for (`overview`), it fits every card, however small. Otherwise it
     * keeps the cards legible: if they do not all fit, it frames the card held (or the middle).
     */
    function fit(animate = true, overview = false) {
      const viewport = $('#viewport');
      const vw = viewport.clientWidth; const vh = viewport.clientHeight;
      const cards = spreads.cards();
      if (!cards.length) {
        const target = { x: vw / 2, y: STAGE_TOP + (vh - STAGE_TOP) / 2, k: 1 };
        if (animate) glideCamera(target, 320); else Object.assign(cam, target);
        return;
      }
      const xs = cards.map((card) => card.x); const ys = cards.map((card) => card.y);
      const b = { x: Math.min(...xs) - 20, y: Math.min(...ys) - 20, w: Math.max(...xs) - Math.min(...xs) + size.w + 40, h: Math.max(...ys) - Math.min(...ys) + size.h + 40 };
      // The kept question lies above the top row: the view takes it in with the cards.
      const asked = questionRoom();
      b.y -= asked;
      b.h += asked;
      const reach = reachWidth();
      const room = { w: vw - 64, h: vh - STAGE_TOP - 40 };
      const whole = Math.min(1.05, room.w / (b.w + reach), room.h / b.h);
      let target;
      if (overview || whole >= LEGIBLE) {
        const k = Math.max(0.2, whole);
        target = { k, x: 32 + (room.w - (b.w + reach) * k) / 2 - b.x * k, y: STAGE_TOP + (room.h - b.h * k) / 2 - b.y * k };
      } else {
        // Each way the cards fit, centre them; each way they do not, centre the card held,
        // but never past the last card.
        const held = cards.find((card) => card.at === current.focus);
        const k = LEGIBLE;
        const axis = (start, length, extent, low, mid) => {
          if (length * k <= extent) return low + (extent - length * k) / 2 - start * k;
          const centred = low + extent / 2 - mid * k;
          return Math.min(low - start * k, Math.max(low + extent - (start + length) * k, centred));
        };
        target = {
          k,
          x: axis(b.x, b.w + reach, room.w, 32, held ? held.x + (size.w + reach) / 2 : b.x + b.w / 2),
          y: axis(b.y, b.h, room.h, STAGE_TOP, held ? held.y + size.h / 2 : b.y + b.h / 2),
        };
      }
      if (animate) glideCamera(target, 340); else Object.assign(cam, target);
    }

    /** Bring the Card held (and what lies within its reach) into view, if it is not. */
    function keepInView(address) {
      const card = current.cards.find((item) => item.at === address);
      if (!card) return;
      const viewport = $('#viewport');
      const vw = viewport.clientWidth; const vh = viewport.clientHeight;
      const left = cam.x + card.x * cam.k; const top = cam.y + card.y * cam.k;
      const right = left + (size.w + reachWidth()) * cam.k;
      const bottom = top + size.h * cam.k;
      if (left >= 24 && right <= vw - 24 && top >= STAGE_TOP && bottom <= vh - 24) return;
      glideCamera({ k: cam.k, x: vw / 2 - (card.x + size.w / 2 + 120) * cam.k, y: STAGE_TOP + (vh - STAGE_TOP) * 0.42 - (card.y + size.h / 2) * cam.k }, 380);
    }

    /** The middle of the view, on the Table plane: where a Card goes on an empty Table. */
    function middle() {
      const viewport = $('#viewport');
      const vw = viewport.clientWidth || 800; const vh = viewport.clientHeight || 600;
      return { x: (vw / 2 - cam.x) / cam.k - size.w / 2, y: ((STAGE_TOP + vh) / 2 - cam.y) / cam.k - size.h / 2 };
    }

    /**
     * Rearrange the Cards: gathered around the one held, lined up in reading order, or stood by
     * tree. With `only`, just those Cards move (the rest stay where the reader put them). The
     * arrangement keeps the middle of the Cards it moves, and they slide one after another.
     */
    function arrange(kind, focusAt, only) {
      const spread = spreads.now();
      if (!spread) return;
      const cards = spreads.cards();
      if (!cards.length) return;
      const addresses = cards.map((card) => card.at);
      const linksOf = (at) => state.byAddress.get(at)?.links || [];
      let pos;
      if (kind === 'gather') {
        const focus = focusAt || (addresses.includes(state.pointer) ? state.pointer : addresses[addresses.length - 1]);
        const near = relatedTo(focus);
        const set = only ? [focus, ...only] : addresses;
        pos = ZtLayout.gather(set.filter((at, i) => set.indexOf(at) === i), focus, (at) => near.has(at), size);
        // Keep the Card held where it lies; its neighbours come to it.
        const held = cards.find((card) => card.at === focus);
        const at = pos.get(focus);
        if (held && at) {
          const dx = held.x - at.x; const dy = held.y - at.y;
          for (const p of pos.values()) { p.x += dx; p.y += dy; }
        }
        if (only) {
          // Only the newcomers move; put each in the free place nearest its ring spot.
          const fixed = cards.filter((card) => !only.includes(card.at)).map(rectOf);
          for (const address of only) {
            const want = pos.get(address);
            if (!want) continue;
            const spot = ZtLayout.freeSpot(fixed, want, size);
            pos.set(address, spot);
            fixed.push({ ...spot, w: size.w, h: size.h });
          }
          pos.delete(focus);
        }
      } else {
        pos = kind === 'line' ? ZtLayout.lineUp(ZtLayout.readingOrder(addresses, linksOf), size) : ZtLayout.byTree(addresses, size);
        const centre = (list) => ({ x: list.reduce((s, p) => s + p.x, 0) / list.length, y: list.reduce((s, p) => s + p.y, 0) / list.length });
        const was = centre(cards); const now = centre([...pos.values()]);
        for (const p of pos.values()) { p.x += was.x - now.x; p.y += was.y - now.y; }
        // Lined up or stood in a drawer, the cards lie in that order: the later on top.
        const rank = new Map([...pos.keys()].map((at, i) => [at, i]));
        spread.cards.sort((a, b) => (rank.get(a.at) ?? -1) - (rank.get(b.at) ?? -1));
      }
      let i = 0;
      for (const card of spread.cards) {
        const p = pos.get(card.at);
        if (!p) continue;
        card.x = p.x; card.y = p.y;
        const el = els.get(card.at);
        if (el) {
          el.style.transitionDelay = Math.min(i, 20) * 22 + 'ms';
          setTimeout(() => { el.style.transitionDelay = ''; }, 900);
        }
        i += 1;
      }
      spreads.changed();
      if (state.mode === 'table') {
        render();
        setTimeout(() => fit(true), 120);
      }
    }

    return {
      render,
      fit,
      middle,
      arrange,
      arriveFrom(address, from) { arrivals.set(address, from); },
      reset() { shown = null; reachOpen = false; },
      /** The Card the Table holds (the Pointer while it lies there), for the distant slot. */
      focus() { return current.focus; },
      /** Re-draw only the slips within reach, so a distant answer arriving adds no motion. */
      refreshReach() { if (state.mode === 'table') renderReach(); },
    };
  })();

  // ---------------------------------------------------------- constellation
  // Every tree as a radial outline, the trees set around one ring (layout.js), and the
  // Links between two trees bundled into one arc whose weight is their count. Attention
  // goes to the Pointer's tree (or, at ROOT, the open Workspace); the rest recedes. Single
  // Links are drawn only for the Pointer and the hovered card.
  const sky = (() => {
    let layout = null;
    let trees = [];
    let dirty = true;
    let loading = null;
    const loads = ZtLayout.latestOnly();
    let hovered = null;
    let hoveredTree = null;
    let hoverFrame = 0;
    let pendingHoverEvent = null;
    let userMoved = false;
    const cam = camera.constellation;
    const canvas = () => $('#sky');

    function build(data) {
      trees = data.trees.map((tree) => tree.tree ? tree : { ...tree, tree: tree.id });
      const { nodes } = data;
      const treeIndices = new Map(trees.map((tree, index) => [tree.tree, index]));
      const hue = (tree) => (24 + (treeIndices.get(tree) ?? 0) * 137.508) % 360;
      const radius = (edge, inbound) => edge === 'root' ? 5.5 : 2.3 + Math.min(inbound, 12) * 0.3;
      if (Array.isArray(nodes) && (nodes.length === 0 || Array.isArray(nodes[0]))) {
        layout = ZtLayout.constellationPacked(nodes, trees);
        layout.dotR = nodes.map((row) => radius(row[3], row[4]));
        layout.maxDotR = 6;
      } else {
        layout = ZtLayout.constellation(nodes, trees);
        layout.dots = nodes.map((node) => ({
          ...node, ...layout.pos.get(node.address), hue: hue(node.tree), r: radius(node.edge, node.inbound),
        }));
        layout.byAddress = new Map(layout.dots.map((dot) => [dot.address, dot]));
      }
      for (const tree of layout.trees) tree.hue = hue(tree.id);
      layout.byTree = new Map(layout.trees.map((tree) => [tree.id, tree]));
      layout.extent = layout.R + Math.max(...layout.trees.map((tree) => tree.r), 0) + 150;
    }

    async function readSky() {
      try {
        const { trees, nodes } = await api('sky');
        return { trees, nodes };
      } catch (error) {
        if (!PORTABLE || !resolveUnavailable(error)) throw error;
        const trees = state.overview.trees;
        const entries = await Promise.all(trees.map((tree) => readTree(tree.tree, cardRevision())));
        return { trees, nodes: entries.flatMap((entry) => [...entry.byAddress.values()]) };
      }
    }

    function dotAt(index) {
      const row = layout.rows[index];
      return { index, address: row[1], title: row[5], tree: trees[row[0]].tree,
        x: layout.x[index], y: layout.y[index], r: layout.dotR[index] };
    }

    function resize() {
      const c = canvas();
      const dpr = window.devicePixelRatio || 1;
      const w = c.clientWidth; const hh = c.clientHeight;
      if (c.width !== Math.round(w * dpr) || c.height !== Math.round(hh * dpr)) {
        c.width = Math.round(w * dpr); c.height = Math.round(hh * dpr);
      }
      return { w, h: hh, dpr };
    }

    /** A Link between two cards: a curve that bows toward the middle of the ring. */
    function arc(ctx, from, x, y, sameTree) {
      ctx.moveTo(from.x, from.y);
      const bow = sameTree ? 0.75 : 0.35;
      ctx.quadraticCurveTo((from.x + x) / 2 * bow, (from.y + y) / 2 * bow, x, y);
    }

    function draw() {
      if (!layout || state.mode !== 'constellation') return;
      const c = canvas();
      const { w, h: hh, dpr } = resize();
      const ctx = c.getContext('2d');
      ctx.setTransform(1, 0, 0, 1, 0, 0);
      ctx.clearRect(0, 0, c.width, c.height);
      ctx.setTransform(dpr * cam.k, 0, 0, dpr * cam.k, dpr * (w / 2 + cam.x), dpr * (hh / 2 + cam.y));
      const px = 1 / cam.k;
      const dark = document.documentElement.dataset.theme === 'dark'
        || (!document.documentElement.dataset.theme && matchMedia('(prefers-color-scheme: dark)').matches);
      const light = dark ? 64 : 40;
      const ink = cssVar('--ink'); const faint = cssVar('--ink-faint'); const link = cssVar('--link');
      const paper = cssVar('--paper');
      const focusAt = state.pointer ? layout.byAddress.get(state.pointer) : null;
      const focus = layout.packed && focusAt != null ? dotAt(focusAt) : focusAt;
      const focusTree = focus ? focus.tree : null;
      const lit = (id) => {
        if (hoveredTree) return id === hoveredTree || id === focusTree;
        if (focusTree) return id === focusTree;
        return (layout.byTree.get(id).workspace || 'human') === state.workspace;
      };

      // Bundled Links between trees.
      ctx.lineCap = 'round';
      for (const bundle of layout.bundles) {
        const a = layout.byTree.get(bundle.a); const b = layout.byTree.get(bundle.b);
        const touch = [hoveredTree, focusTree].some((id) => id && (id === bundle.a || id === bundle.b));
        ctx.beginPath();
        ctx.moveTo(a.x, a.y);
        ctx.quadraticCurveTo((a.x + b.x) * 0.16, (a.y + b.y) * 0.16, b.x, b.y);
        ctx.strokeStyle = touch ? link : faint;
        // Until a tree is held or pointed at, the bundles between trees are a faint wash: the trees
        // and their names are the landmarks (GUI-06).
        ctx.globalAlpha = touch ? 0.42 : (focusTree || hoveredTree ? 0.05 : 0.08);
        ctx.lineWidth = Math.max(px, 1 + 1.7 * Math.log2(1 + bundle.count));
        ctx.stroke();
      }
      // Term uses between trees, only while Term edges are shown (S16, #158): a dotted pencil arc
      // bowed a little further in than the ordinary bundle of the same pair.
      if (state.termEdges) {
        ctx.setLineDash([1.5 * px, 4 * px]);
        for (const bundle of layout.termBundles) {
          const a = layout.byTree.get(bundle.a); const b = layout.byTree.get(bundle.b);
          const touch = [hoveredTree, focusTree].some((id) => id && (id === bundle.a || id === bundle.b));
          ctx.beginPath();
          ctx.moveTo(a.x, a.y);
          ctx.quadraticCurveTo((a.x + b.x) * 0.06, (a.y + b.y) * 0.06, b.x, b.y);
          ctx.strokeStyle = touch ? ink : faint;
          ctx.globalAlpha = touch ? 0.5 : (focusTree || hoveredTree ? 0.1 : 0.22);
          ctx.lineWidth = Math.max(px, 0.8 + 0.9 * Math.log2(1 + bundle.count)) * (touch ? 1 : 0.8);
          ctx.stroke();
        }
        ctx.setLineDash([]);
      }

      // Each tree's disc and its outline edges.
      for (const tree of layout.trees) {
        const on = lit(tree.id);
        ctx.globalAlpha = on ? 0.9 : 0.5;
        ctx.beginPath();
        ctx.arc(tree.x, tree.y, tree.r, 0, Math.PI * 2);
        ctx.fillStyle = paper;
        ctx.fill();
        ctx.lineWidth = (on ? 1.4 : 1) * px;
        ctx.strokeStyle = cssVar(tree.workspace === 'agent' ? '--agent' : '--human');
        ctx.globalAlpha = on ? 0.55 : 0.2;
        ctx.stroke();
        ctx.beginPath();
        if (layout.packed) {
          for (let i = 0; i < tree.edges.length; i += 2) {
            const parent = tree.edges[i]; const child = tree.edges[i + 1];
            ctx.moveTo(layout.x[parent], layout.y[parent]);
            ctx.lineTo(layout.x[child], layout.y[child]);
          }
        } else {
          for (const [address, p] of tree.local) {
            const up = tree.outline.up.get(address);
            if (up == null) continue;
            const q = tree.local.get(up);
            ctx.moveTo(tree.x + q.x, tree.y + q.y);
            ctx.lineTo(tree.x + p.x, tree.y + p.y);
          }
        }
        ctx.strokeStyle = `hsl(${tree.hue} 40% ${light}%)`;
        ctx.globalAlpha = on ? 0.5 : 0.16;
        ctx.lineWidth = 1.1 * px;
        ctx.stroke();
      }

      // Cards.
      if (layout.packed) {
        for (const tree of layout.trees) {
          ctx.globalAlpha = lit(tree.id) ? 1 : 0.32;
          ctx.fillStyle = `hsl(${tree.hue} ${tree.kind === 'literature' ? 62 : 52}% ${light}%)`;
          ctx.beginPath();
          const rootIndices = [];
          for (const idx of tree.nodeIndices) {
            if (layout.rows[idx][3] === 'root') { rootIndices.push(idx); continue; }
            const x = layout.x[idx]; const y = layout.y[idx]; const r = layout.dotR[idx];
            ctx.moveTo(x + r, y);
            ctx.arc(x, y, r, 0, Math.PI * 2);
          }
          ctx.fill();
          for (const rootIdx of rootIndices) {
            ctx.beginPath();
            ctx.arc(layout.x[rootIdx], layout.y[rootIdx], layout.dotR[rootIdx], 0, Math.PI * 2);
            ctx.fill();
            ctx.lineWidth = 2 * px; ctx.strokeStyle = paper; ctx.stroke();
          }
        }
      } else {
        for (const dot of layout.dots) {
          ctx.globalAlpha = lit(dot.tree) ? 1 : 0.32;
          ctx.beginPath();
          ctx.arc(dot.x, dot.y, dot.r, 0, Math.PI * 2);
          ctx.fillStyle = `hsl(${dot.hue} ${dot.kind === 'literature' ? 62 : 52}% ${light}%)`;
          ctx.fill();
          if (dot.edge === 'root') { ctx.lineWidth = 2 * px; ctx.strokeStyle = paper; ctx.stroke(); }
        }
      }

      // Single Links: the Pointer's in blue, the hovered card's in ink.
      // A Term use is a dotted pencil line with a dotted ring, drawn only while Term edges are shown
      // (S16, #158); the ordinary Links keep their solid lines and rings.
      const spray = (source, color, alpha) => {
        if (!source) return;
        let from = source;
        if (layout.packed) {
          const [, , , , , , links = [], terms = []] = layout.rows[source.index];
          const termSet = new Set(terms);
          from = { links: [...new Set([...links, ...terms])], term_use_targets: terms,
            ordinary_and_term: links.filter((target) => termSet.has(target)) };
        }
        const split = ZtLayout.edgeSplit(from, state.termEdges);
        const strand = (targets, dash, stroke, a, width) => {
          ctx.setLineDash(dash);
          ctx.beginPath();
          for (const target of targets) {
            if (layout.packed) {
              if (target !== source.index) arc(ctx, source, layout.x[target], layout.y[target],
                layout.nodeTreeIdx[source.index] === layout.nodeTreeIdx[target]);
            } else {
              const to = layout.byAddress.get(target);
              if (to && to !== source) arc(ctx, source, to.x, to.y, source.tree === to.tree);
            }
          }
          ctx.strokeStyle = stroke; ctx.globalAlpha = a; ctx.lineWidth = width;
          ctx.stroke();
          for (const target of targets) {
            if (layout.packed) {
              if (target === source.index) continue;
              ctx.beginPath();
              ctx.arc(layout.x[target], layout.y[target], layout.dotR[target] + 2.5 * px, 0, Math.PI * 2);
            } else {
              const to = layout.byAddress.get(target);
              if (!to || to === source) continue;
              ctx.beginPath();
              ctx.arc(to.x, to.y, to.r + 2.5 * px, 0, Math.PI * 2);
            }
            ctx.lineWidth = 1.4 * px; ctx.strokeStyle = stroke; ctx.globalAlpha = Math.min(1, a + 0.2);
            ctx.stroke();
          }
          ctx.setLineDash([]);
        };
        strand(split.links, [], color, alpha, 1.3 * px);
        if (split.terms.length) strand(split.terms, [1.5 * px, 3.5 * px], cssVar('--ink-soft'), Math.max(0.45, alpha - 0.1), 1.2 * px);
      };
      spray(focus, link, 0.75);
      if (hovered && (layout.packed ? hovered.index !== focus?.index : hovered !== focus)) spray(hovered, ink, 0.55);
      if (focus) {
        ctx.globalAlpha = 1;
        ctx.beginPath();
        ctx.arc(focus.x, focus.y, focus.r + 5 * px, 0, Math.PI * 2);
        ctx.lineWidth = 2.5 * px;
        ctx.strokeStyle = cssVar('--pointer');
        ctx.stroke();
      }

      // Tree labels sit outside the ring, so they never cover a disc. Zoomed out, labels that would
      // overlap give way (GUI-06): the lit trees first, then the larger ones, so the ring reads.
      ctx.textBaseline = 'middle';
      const placed = [];
      const ranked = [...layout.trees].sort((a, b) => Number(lit(b.id)) - Number(lit(a.id)) || b.count - a.count);
      for (const tree of ranked) {
        const on = lit(tree.id);
        const dx = Math.cos(tree.angle); const dy = Math.sin(tree.angle);
        const x = tree.x + dx * (tree.r + 12 * px); const y = tree.y + dy * (tree.r + 12 * px);
        const align = Math.abs(dx) < 0.3 ? 'center' : dx > 0 ? 'left' : 'right';
        ctx.textAlign = align;
        const title = tree.title || tree.id;
        const label = title.length > 18 ? title.slice(0, 17) + '…' : title;
        ctx.font = `${on ? 600 : 400} ${13 * px}px ${cssVar('--serif')}`;
        const w = Math.max(ctx.measureText(label).width, 9 * 6.5 * px);
        const left = align === 'center' ? x - w / 2 : align === 'left' ? x : x - w;
        const top0 = y + (Math.abs(dx) < 0.3 ? dy * 6 * px : 0) - 9 * px;
        const box = { l: left - 3 * px, r: left + w + 3 * px, t: top0, b: top0 + 26 * px };
        if (!on && placed.some((o) => box.l < o.r && box.r > o.l && box.t < o.b && box.b > o.t)) continue;
        placed.push(box);
        ctx.fillStyle = on ? ink : faint;
        ctx.globalAlpha = on ? 0.95 : 0.7;
        const ly = y + (Math.abs(dx) < 0.3 ? dy * 6 * px : 0);
        ctx.fillText(label, x, ly);
        ctx.font = `${10.5 * px}px ${cssVar('--mono')}`;
        ctx.fillStyle = faint;
        ctx.fillText(`${tree.id} · ${tree.count}`, x, ly + 15 * px);
      }

      // The two Workspaces, named inside the ring at the middle of their arcs.
      ctx.textAlign = 'center';
      for (const id of ['human', 'agent']) {
        const own = layout.trees.filter((tree) => (tree.workspace || 'human') === id);
        if (!own.length || !layout.R) continue;
        const sx = own.reduce((s, t) => s + Math.cos(t.angle), 0);
        const sy = own.reduce((s, t) => s + Math.sin(t.angle), 0);
        const len = Math.hypot(sx, sy) || 1;
        const inner = Math.max(40, layout.R - Math.max(...own.map((t) => t.r)) - 46);
        ctx.font = `700 ${10.5 * px}px ${cssVar('--sans')}`;
        ctx.fillStyle = cssVar(id === 'agent' ? '--agent' : '--human');
        ctx.globalAlpha = id === state.workspace ? 0.9 : 0.5;
        ctx.fillText(`${wsLabel(id).toUpperCase()} · ${own.reduce((s, t) => s + t.count, 0)}`, sx / len * inner, sy / len * inner);
      }
      ctx.globalAlpha = 1;
    }

    function screenToWorld(event) {
      const rect = canvas().getBoundingClientRect();
      return {
        x: (event.clientX - rect.left - rect.width / 2 - cam.x) / cam.k,
        y: (event.clientY - rect.top - rect.height / 2 - cam.y) / cam.k,
      };
    }

    function pick(event) {
      if (!layout) return { dot: null, tree: null };
      const p = screenToWorld(event);
      const hit = 11 / cam.k;
      let best = hit * hit;
      if (layout.packed) {
        let tree = null;
        let dotIdx = -1;
        let lastInside = -1;
        let insideDist = 0;
        const intersecting = [];
        const pad = Math.max(hit, layout.maxDotR);
        for (const candidate of layout.trees) {
          const dx = candidate.x - p.x; const dy = candidate.y - p.y;
          const dist2 = dx * dx + dy * dy;
          if (!tree && dist2 <= (candidate.r + 6) ** 2) tree = candidate;
          const bound = candidate.r + pad;
          if (dist2 <= bound * bound) intersecting.push(candidate);
        }
        const distance = (idx) => {
          const dx = layout.x[idx] - p.x; const dy = layout.y[idx] - p.y;
          return dx * dx + dy * dy;
        };
        for (const candidate of intersecting) {
          for (const idx of candidate.nodeIndices) {
            const d = distance(idx);
            const r = layout.dotR[idx];
            if (d < best || (d === best && idx < dotIdx)) { dotIdx = idx; best = d; }
            if (d < r * r && idx > lastInside) { lastInside = idx; insideDist = d; }
          }
        }
        // The original row-order scan always accepts a hit within a dot's own radius.
        // If it accepted one after the nearest hit, only subsequent rows can supersede it.
        if (lastInside > dotIdx) {
          dotIdx = lastInside;
          best = insideDist;
          for (const candidate of intersecting) {
            for (const idx of candidate.nodeIndices) {
              if (idx <= lastInside) continue;
              const d = distance(idx);
              if (d < best || (d === best && idx < dotIdx)) { dotIdx = idx; best = d; }
            }
          }
        }
        return { dot: dotIdx < 0 ? null : dotAt(dotIdx), tree };
      }
      let dot = null;
      for (const node of layout.dots) {
        const d = (node.x - p.x) ** 2 + (node.y - p.y) ** 2;
        if (d < Math.max(best, node.r * node.r)) { dot = node; best = d; }
      }
      const tree = layout.trees.find((t) => (t.x - p.x) ** 2 + (t.y - p.y) ** 2 <= (t.r + 6) ** 2) || null;
      return { dot, tree };
    }

    function applyHover(event) {
      const { dot, tree } = pick(event);
      const label = $('#sky-label');
      const treeId = dot ? null : tree ? tree.id : null;
      if ((dot?.index ?? dot?.address) !== (hovered?.index ?? hovered?.address) || treeId !== hoveredTree) {
        hovered = dot;
        hoveredTree = treeId;
        draw();
      }
      if (!dot && !tree) { label.hidden = true; canvas().style.cursor = ''; return; }
      const rect = canvas().getBoundingClientRect();
      const at = dot || tree;
      label.hidden = false;
      label.replaceChildren(...(dot
        ? [h('span', { class: 'addr', text: dot.address + '  ' }), dot.title || '(untitled)']
        : [h('span', { class: 'addr', text: tree.id + '  ' }), `${tree.title || '(untitled)'} · ${tree.count} cards`]));
      label.style.left = (rect.width / 2 + cam.x + at.x * cam.k) + 'px';
      label.style.top = (rect.height / 2 + cam.y + (at.y - at.r) * cam.k) + 'px';
      canvas().style.cursor = 'pointer';
    }

    function cancelHover() {
      if (hoverFrame) cancelAnimationFrame(hoverFrame);
      hoverFrame = 0;
      pendingHoverEvent = null;
    }

    const self = {
      invalidate() {
        loads.begin();
        cancelHover();
        dirty = true;
        layout = hovered = hoveredTree = null;
      },
      show() {
        if (state.mode !== 'constellation') return;
        if (layout && !dirty) {
          if (!userMoved) self.fit(false);
          draw();
          return;
        }
        if (loading) { $('#sky-loading').hidden = false; return; }
        const seq = loads.begin();
        // The whole archive is read and laid out before the first frame: say so at once (GUI-06).
        const note = $('#sky-loading');
        note.querySelector('.vl-text').textContent = `Laying out ${state.overview?.stats?.total?.toLocaleString?.() ?? 'all'} cards in ${state.overview?.trees?.length ?? ''} trees…`;
        note.hidden = false;
        loading = readSky().then((data) => {
          if (!loads.isLatest(seq) || state.mode !== 'constellation') return;
          build(data);
          dirty = false;
          if (!userMoved) self.fit(false);
          draw();
        }).catch((error) => {
          if (loads.isLatest(seq) && state.mode === 'constellation') fail(error);
        }).finally(() => {
          loading = null;
          if (!loads.isLatest(seq) && state.mode === 'constellation') self.show();
          else $('#sky-loading').hidden = true;
        });
      },
      draw,
      fit(drawAfter = true) {
        if (!layout) return;
        const c = canvas();
        // The whole ring fits, however many trees it holds: the first view shows every tree.
        cam.k = Math.max(0.01, Math.min(2.2, (c.clientWidth - 40) / (2 * layout.extent), (c.clientHeight - 40) / (2 * layout.extent)));
        cam.x = 0;
        cam.y = 0;
        if (drawAfter) draw();
      },
      pan(dx, dy) { userMoved = true; cam.x += dx; cam.y += dy; draw(); },
      zoom(factor, px, py) {
        userMoved = true;
        const c = canvas();
        const ox = px - c.clientWidth / 2; const oy = py - c.clientHeight / 2;
        const k = Math.max(0.01, Math.min(6, cam.k * factor));
        cam.x = ox - (ox - cam.x) * (k / cam.k);
        cam.y = oy - (oy - cam.y) * (k / cam.k);
        cam.k = k;
        draw();
      },
      hover(event) {
        pendingHoverEvent = { clientX: event.clientX, clientY: event.clientY };
        if (!hoverFrame) {
          hoverFrame = requestAnimationFrame(() => {
            hoverFrame = 0;
            const pos = pendingHoverEvent;
            pendingHoverEvent = null;
            if (pos && state.mode === 'constellation') applyHover(pos);
          });
        }
      },
      leave() {
        cancelHover();
        if (hovered || hoveredTree) { hovered = null; hoveredTree = null; draw(); }
        $('#sky-label').hidden = true;
        canvas().style.cursor = '';
      },
      click(event) {
        const { dot, tree } = pick(event);
        if (dot) go(dot.address);
        else if (tree) go(tree.root);
      },
    };
    return self;
  })();

  // ----------------------------------------------------------- distant card
  // One low-salience slot beside the reader's Links and the Table's neighbours (S19, #108, design
  // §10.2). Its subject is the Card the reader has open or holds: the service names at most one
  // Card of another book that shares an accepted register term or a model name, with one line of
  // evidence. It stays faint until the reader points at it or tabs into it, and it never competes
  // with the held Card's ink, place, or motion. Opening, laying, or replying writes no Link: Reply
  // opens the ordinary human draft for an agent Card, and laying a Card is the Table's own action.
  // The answer is cached per read (Card, archive fingerprint, Table) so a repaint asks nothing.
  const distant = { key: null, value: null, pending: null, poll: null };

  /** The Table's Cards and the archive read an answer belongs to. */
  function distantKey(at) {
    const lying = (spreads.now()?.cards || []).map((card) => card.at).sort().join(',');
    return [at, state.fingerprint || '', lying, bridgeReport()].join('|');
  }

  /** Ask for the open Card's one distant Card; an answer for the same read is reused. */
  function requestDistant() {
    const card = state.card;
    if (!card) {
      distant.key = null;
      distant.value = null;
      distant.pending = null;
      return;
    }
    // A tree root is navigation: it has neither the slot nor evidence to ask about.
    if (card.context !== 'regular') return;
    const key = distantKey(card.address);
    if (distant.key === key || distant.pending === key) return;
    distant.pending = key;
    const lying = spreads.cards().map((item) => item.at);
    const report = bridgeReport();
    api('distant?at=' + enc(card.address) + (lying.length ? '&table=' + lying.map(enc).join(',') : '') + (report ? '&report=' + encodeURIComponent(report) : '')).then((value) => {
      if (distant.pending !== key) return;
      distant.pending = null;
      distant.key = key;
      distant.value = value && value.at === card.address ? value : null;
      paintDistant();
      // The helper may answer after this paint: ask once more shortly while it is pending.
      if (value && value.report && value.report.status === 'pending') scheduleBridgePoll(card.address);
    }, () => {
      // An unreadable suggestion leaves the reader as it is: no slot and no message (AC07).
      if (distant.pending !== key) return;
      distant.pending = null;
      distant.key = key;
      distant.value = null;
      paintDistant();
    });
  }

  /** The distant Card of one Card, when the answer belongs to this read of it. */
  function distantValue(at) {
    const value = distant.value;
    return value && value.at === at && value.candidate ? value.candidate : null;
  }

  /** The one Card of the slot: its address and title, one line of evidence, and its actions. */
  function distantBody(at) {
    const candidate = distantValue(at);
    if (!candidate) return null;
    const source = candidate.source === 'bridge_report' ? 'bridge report'
      : candidate.source === 'model_name' ? 'model name' : 'register term';
    const agent = candidate.workspace === 'agent';
    return h('div', {
      class: 'distant', role: 'note', 'aria-label': `Distant card ${candidate.address}`,
    },
      h('div', { class: 'distant-head' },
        h('span', { class: 'lbl', text: 'Distant' }),
        h('span', { class: 'kind', text: source })),
      h('button', {
        class: 'distant-open', title: `${candidate.title} · ${candidate.address} — open it`,
        onclick: () => go(candidate.address),
      },
        h('span', { class: 't' }, titleNodes(candidate.title || '(untitled)')),
        h('span', { class: 'addr', text: candidate.address })),
      h('p', { class: 'distant-why', text: candidate.reason }),
      h('div', { class: 'distant-actions' },
        h('button', {
          class: 'distant-lay', text: 'Lay on the Table',
          title: 'Lay it beside this Card; it writes no Link',
          onclick: () => { toggleTable(candidate.address); },
        }),
        agent && ZtFeatures.allows(state.features, 'reply') ? h('button', {
          class: 'distant-reply', text: 'Reply',
          title: 'Answer this agent Card with a human Card; the draft opens empty',
          onclick: () => replyTo(candidate).catch(fail),
        }) : null),
    );
  }

  /** The slot that holds one distant Card; the two views create it, paintDistant fills it. */
  function distantSlot(where) {
    return h('div', { class: 'distant-slot', 'data-distant': where, hidden: true });
  }

  /** Fill every distant slot from the cached answer, and hide a slot that has none. */
  function paintDistant() {
    for (const slot of document.querySelectorAll('[data-distant]')) {
      const at = slot.dataset.distant === 'reader' ? state.card?.address : tableView.focus();
      const body = at ? distantBody(at) : null;
      slot.replaceChildren(...(body ? [body] : []));
      slot.hidden = !body;
    }
    paintBridgeStatus();
  }

  // ------------------------------------------------------- bridge report (S20, #112)
  // The reader may select one existing immutable Bridge report. Its exact path stays in this
  // browser session only, never in the archive: the service projects that one file read-only
  // through the installed helper, caches the answer by report hash and archive revision, and the
  // distant slot prefers its still-current proposals. A missing report, a missing helper, a
  // changed endpoint, or a timeout leaves the term or model suggestion and the Card usable, and
  // one small line says what happened. Nothing here applies a Bridge: acceptance still names the
  // report id and its exact proposal ids in the digest compiler.
  const BRIDGE_SELECTION = 'zt-bridge-report';

  /** The report path the reader selected in this browser session, or an empty string. */
  function bridgeReport() {
    try { return sessionStorage.getItem(BRIDGE_SELECTION) || ''; } catch { return ''; }
  }

  /** Keep the selected path for this browser session and read the slot again. */
  function setBridgeReport(path) {
    try {
      if (path) sessionStorage.setItem(BRIDGE_SELECTION, path);
      else sessionStorage.removeItem(BRIDGE_SELECTION);
    } catch { /* private mode */ }
    stopBridgePoll();
    distant.key = null;
    distant.value = null;
    distant.pending = null;
    paintDistant();
    requestDistant();
  }

  /** The reader chooses one existing report; an empty answer stops using one. */
  async function useBridgeReport() {
    if (notInPortable('A Bridge report')) return;
    const path = await promptValue('Use a Bridge report',
      'The exact path of an existing proposals.json. The service reads only that file and never scans a folder for a newer report. Leave it empty to stop using a report.',
      bridgeReport());
    if (path === null) return;
    setBridgeReport(path.trim());
  }

  /** The selected report's status for one Card, when the last read carries one. */
  function bridgeStatus(at) {
    const value = distant.value;
    return value && value.at === at && value.report ? value.report : null;
  }

  /** One line for the selected report: what the helper answered, and what it means for the slot. */
  function bridgeStatusText(report) {
    if (!report) return '';
    const count = report.candidates || 0;
    const first = (report.errors || [])[0];
    switch (report.status) {
      case 'pending': return 'Bridge report: reading the selected report…';
      case 'done': return `Bridge report ${report.report_id}: ${count} current proposal${count === 1 ? '' : 's'}`;
      case 'stale': return `Bridge report ${report.report_id}: its endpoints changed, so no proposal is current`;
      case 'not_in_report': return `Bridge report ${report.report_id}: no proposal names this Card`;
      case 'missing_report': return 'Bridge report not found at the selected path; showing term and model evidence.';
      case 'missing_helper': return 'Bridge report helper is not installed; showing term and model evidence.';
      case 'timeout': return 'Bridge report helper took longer than ten seconds; showing term and model evidence.';
      case 'invalid_report': return `Bridge report is not a valid immutable report${first ? ': ' + first : ''}`;
      default: return `Bridge report could not be read${first ? ': ' + first : ''}`;
    }
  }

  /** The one small line under the slot; it carries the clear action and never a candidate tray. */
  function bridgeStatusSlot() {
    return h('div', { class: 'bridge-status', 'data-bridge-status': 'reader', role: 'status', 'aria-live': 'polite', hidden: true });
  }

  /** Fill the report status line; the helper may answer after the slot was first painted. */
  function paintBridgeStatus() {
    for (const slot of document.querySelectorAll('[data-bridge-status]')) {
      const at = state.card?.address;
      const text = at ? bridgeStatusText(bridgeStatus(at)) : '';
      slot.hidden = !text;
      slot.replaceChildren(...(text ? [
        h('span', { class: 't', text }),
        h('button', {
          class: 'bridge-clear', title: 'Stop using this Bridge report; nothing in the archive changes',
          text: '×', onclick: () => setBridgeReport(''),
        }),
      ] : []));
    }
  }

  /** Stop a scheduled re-read of a pending helper answer. */
  function stopBridgePoll() {
    if (distant.poll) clearTimeout(distant.poll);
    distant.poll = null;
  }

  /** Ask once more shortly while the installed helper is still working; never per repaint. */
  function scheduleBridgePoll(at) {
    stopBridgePoll();
    distant.poll = setTimeout(() => {
      distant.poll = null;
      if (!state.card || state.card.address !== at || !bridgeReport()) return;
      const report = bridgeStatus(at);
      if (!report || report.status !== 'pending') return;
      distant.key = null;
      requestDistant();
    }, 700);
  }

  // ----------------------------------------------------------------- reader
  function chip(link, extraClass) {
    const cross = !link.broken && link.workspace && state.card && link.workspace !== state.card.workspace;
    return h('button', {
      class: 'chip' + (link.broken ? ' broken' : '') + (cross ? ' cross ' + link.workspace : '') + (extraClass ? ' ' + extraClass : ''),
      title: link.broken ? 'Broken link' : cross ? `${link.title} · ${wsLabel(link.workspace)} workspace` : link.title,
      onclick: link.broken ? null : () => go(link.address),
    }, h('span', { class: 'addr', text: link.address }),
    // An untitled Connection root shows its address alone.
    untitledRoot({ address: link.address, title: link.title }) ? null : h('span', { class: 't' }, link.broken ? 'missing' : titleNodes(link.title || '(untitled)')));
  }

  /** A row of chips that folds when it is long (#242): more than sixty show fifty and a "+N more"
   *  chip that lays out the rest. */
  function chipRow(links, make, total = links.length, loadAll = null) {
    // A lean Card answer carries the first fifty of `total` (#255): what it lacks is read when the
    // reader asks for the rest.
    const shown = Math.min(ZtLayout.foldRows(total).shown, links.length);
    const hidden = total - shown;
    const row = h('div', { class: 'chips' }, links.slice(0, shown).map((link) => make(link)));
    if (hidden > 0) {
      const more = h('button', {
        class: 'chip more', title: `Show the other ${hidden}`, text: `+${hidden} more`,
        onclick: async () => {
          const all = links.length >= total || !loadAll ? links : await loadAll();
          more.replaceWith(...all.slice(shown).map((link) => make(link)));
        },
      });
      row.append(more);
    }
    return row;
  }

  /** A Card body as nodes, with each long table cut to its first rows before it reaches the page
   *  (#242): a generated Term or Cited list of hundreds of rows costs only what is shown. The rest
   *  lies behind "Show all N rows" and is wired like the body when it is laid out. */
  function bodyNodes(html, ctx) {
    const deferred = [];
    if (/<table\b/i.test(html)) {
      // The Markdown renderer emits explicit tbody and tr tags. Keep the tail as HTML until
      // the reader opens it. Unusual authored tables still use the DOM fallback below.
      html = html.replace(/<table\b[^>]*>(?:(?!<\/?table\b)[\s\S])*<\/table\s*>/gi, (table) =>
        table.replace(/(<tbody\b[^>]*>)([\s\S]*?)<\/tbody\s*>/i, (body, open, rows) => {
          const starts = [...rows.matchAll(/<tr\b[^>]*>/gi)];
          const fold = ZtLayout.foldRows(starts.length);
          if (!fold.hidden) return body;
          const cut = starts[fold.shown].index;
          const index = deferred.push({ html: rows.slice(cut), fold }) - 1;
          return open.slice(0, -1) + ` data-zt-row-tail="${index}">` + rows.slice(0, cut) + '</tbody>';
        }));
    }
    const template = document.createElement('template');
    template.innerHTML = html;
    for (const table of template.content.querySelectorAll('table')) {
      const body = table.tBodies[0];
      if (!body) continue;
      const tail = deferred[body.dataset.ztRowTail];
      delete body.dataset.ztRowTail;
      const fold = tail?.fold ?? ZtLayout.foldRows(body.rows.length);
      if (!fold.hidden) continue;
      const rest = tail ? null : [...body.rows].slice(fold.shown);
      for (const row of rest || []) row.remove();
      const all = fold.shown + fold.hidden;
      const button = h('button', {
        class: 'btn table-more', title: `Lay out the other ${fold.hidden} rows`, text: `Show all ${all} rows`,
        onclick: () => {
          if (tail) body.insertAdjacentHTML('beforeend', tail.html);
          else body.append(...rest);
          for (const row of rest || [...body.rows].slice(fold.shown)) wireMarkdown(row, ctx);
          button.remove();
        },
      });
      table.after(button);
    }
    return template.content;
  }

  /** The ordinary Reverse links of a Card; an older answer without the split keeps `inbound`. */
  function referredBy(card) { return Array.isArray(card.reverse_links) ? card.reverse_links : card.inbound; }

  /** How many Cards refer to this one: the lean answer carries the first fifty and the count (#255). */
  function referredCount(card) {
    return Array.isArray(card.reverse_links) ? card.reverse_count ?? card.reverse_links.length : card.inbound_count ?? card.inbound.length;
  }

  /** The open Card with a part the lean answer leaves out (#255): `text` (the stored text) or
   *  `inbound` (every inbound, Reverse-link and Term-use entry). Read when the reader asks. */
  async function cardWith(card, part) {
    const via = card.model && card.model.head ? '&via=' + enc(card.model.head.address) : '';
    return api('card?at=' + enc(card.address) + (part === 'text' ? '&text=1' : '&inbound=all') + via);
  }

  /** The Cards that write a Term use `[[label@address]]` to this Card, in address order (S11, #153). */
  function termUses(card) { return Array.isArray(card.term_uses) ? card.term_uses : []; }

  /** How many Cards use this Term: the lean answer carries the first fifty and the count (#255). */
  function termUseCount(card) { return card.term_use_count ?? termUses(card).length; }

  /** A Term-use chip: the ordinary chip with the authored word the source wrote for this Term. */
  function termUseChip(link) {
    const el = chip(link, 'term-use');
    if (link.label) {
      el.insertBefore(h('span', { class: 'term-word', title: `written as “${link.label}”`, text: link.label }), el.lastChild);
    }
    return el;
  }

  function actionButton(label, key, handler, options = {}) {
    return h('button', {
      class: 'btn' + (options.primary ? ' primary' : '') + (options.danger ? ' danger' : '') + (options.cls ? ' ' + options.cls : ''),
      disabled: options.disabled,
      title: options.title,
      onclick: (event) => {
        if (event.currentTarget.closest('#reader') && actionSubject().kind === 'pending') return;
        Promise.resolve().then(handler).catch(fail);
      },
    }, label, key ? h('kbd', { text: key }) : null);
  }

  function paintReader() {
    renderReader();
    const reader = $('#reader');
    if (state.conn) {
      // A station reads as its Card; a missing station as the same card, empty.
      if (!state.card) reader.replaceChildren(...missingStationCard());
      const coordinates = coordinateInspector(state.card);
      if (coordinates) reader.append(coordinates);
      if (state.conn.companion) reader.append(companionPane(state.conn.companion));
      if (state.conn.lens) reader.append(lensPane(state.conn.lens));
    } else if (state.card && (!PORTABLE || state.tree?.byCoord)) {
      reader.append(homeExtras(state.card));
    }
    if (!state.conn && state.excursion) {
      const back = state.excursion;
      reader.prepend(h('button', { class: 'mini-btn back-to-station', title: 'Return to the exact station you left', text: `↩ Back to station ${back.label}`, onclick: () => openStation(back.id) }));
    }
  }

  /** The late Map adds coordinate details without rebuilding the open Card. */
  function paintReaderMapDetails(card) {
    const reader = $('#reader');
    const head = $('.card-head', reader);
    if (!head) return;
    const station = currentCoordinate();
    $('#coord-stamps', head)?.replaceWith(coordinateHead(card));
    applyCardAppearance(head, cardAppearance(card, { host: state.tree, station }));
    const crossings = $('.cross-exits', reader);
    const exits = crossingExits(card, station);
    crossings.replaceChildren(...exits.map((exit) => crossingExitLink(exit, card)));
    crossings.hidden = exits.length === 0;
    const extras = $('#home-extras', reader);
    if (extras) {
      const before = $('.coordinate-inspector', extras);
      const inspector = coordinateInspector(card);
      before?.remove();
      if (inspector) extras.prepend(inspector);
    }
  }

  const MAX_RENDERED_CARDS = 8;
  const renderedCards = new Map();

  function renderedBody(card) {
    const ctx = {
      card,
      cardId: card.card_id,
      coordId: null,
      fingerprint: card.authored_fingerprint,
      canEdit: !PORTABLE && !!card.writable && !card.lock,
      mode: PORTABLE ? 'portable' : 'saved',
    };
    const key = JSON.stringify([card.card_id || card.address, contentRevisionOf(card),
      card.authored_fingerprint || card.html || '', card.workspace || '', ctx.canEdit]);
    const palette = theme();
    const cached = lruGet(renderedCards, key);
    if (cached) {
      if (cached.palette !== palette) {
        wireCharts(cached.md);
        cached.palette = palette;
      }
      if (!cached.md.isConnected && printSizer) {
        for (const figure of cached.md.querySelectorAll('figure.zt-print')) printSizer.observe(figure);
      }
      return cached.md;
    }
    const md = h('div', { class: 'md' });
    if (card.body.trim()) md.append(bodyNodes(card.html, ctx));
    else md.append(h('p', { class: 'empty', text: 'No body yet — press e to write in Markdown.' }));
    wireMarkdown(md, ctx);
    wireUnitReader(md, card);
    lruSet(renderedCards, key, { md, palette }, MAX_RENDERED_CARDS);
    return md;
  }

  function renderReader() {
    const reader = $('#reader');
    const subject = actionSubject();
    const card = subject.card ?? state.card;
    if (!card) {
      const missing = missingCoordinate();
      if (missing) {
        reader.replaceChildren(...missingStationCard(missing));
        return;
      }
      if (!state.overview) return;
      const summary = (state.overview.workspaces || []).find((item) => item.id === state.workspace)
        || { cards: 0, topic_trees: 0, literature_trees: 0 };
      reader.replaceChildren(h('div', { class: 'welcome' },
        h('h2', { text: 'ROOT' }),
        h('p', {}, h('span', { class: 'ws-tag ' + state.workspace, text: `${wsLabel(state.workspace)} workspace` })),
        h('p', { text: `${summary.cards} cards in ${summary.topic_trees} Topic trees and ${summary.literature_trees} Literature trees. Pick a stack on the desk, a drawer in the cabinet, or type a command above.` }),
        h('dl', {}, [
          ['go <target>', 'open a Location or Citation key'],
          ['t <title>', 'start a Topic'],
          ['l', 'add a Literature Card from BibTeX'],
          [': · / or Ctrl+K', 'command bar · search every card'],
          ['Alt+← →', 'back · forward through the cards you visited'],
          ['↑ ↓ →', 'walk parent · direct · side in the map'],
          ['c · Ctrl+C', 'copy the open card’s address (Ctrl+C with nothing selected)'],
          ['x', 'unfold the whole tree, or fold it back around the pointer'],
          ['p · P', 'lay the card on the Table · with every card it relates to'],
          ['s', 'study a mathematical unit on the desk, one station at a time'],
          ['v', 'switch Map / Table / Constellation'],
          ['w · ws', 'switch the human / agent workspace'],
        ].flatMap(([key, text]) => [h('dt', { text: key }), h('dd', { text })]),
        ),
        h('div', { class: 'actions' },
          actionButton('New Topic', 't', () => newCard('topic', ''), { primary: true }),
          actionButton('New Literature', 'l', () => newLiterature()),
        ),
      ));
      return;
    }
    const kindLabel = { topic: 'Topic', literature: 'Literature', regular: 'Card' }[card.kind];
    const md = renderedBody(card);
    const regular = card.context === 'regular';
    const station = subject.connection ? subject.station : null;
    const mounted = station && (station.is_filing === false
      || (station.is_filing == null && station.origin !== 'native' && station.origin !== 'root'));
    const exits = station ? [] : crossingExits(card, subject.station);
    const appearance = cardAppearance(card, {
      host: state.conn?.tree ?? state.tree, station: subject.station ?? currentCoordinate(),
    });
    const rootTree = card.context === 'tree-root' ? {
      tree: appearance.homeKey, tree_id: appearance.homeTreeId, workspace: card.workspace,
      tree_style_id: card.tree_style_id, archive_revision: card.archive_revision, can_style_tree: card.can_style_tree,
    } : null;
    // S05 (#128): a write the Card's Lock state refuses stays in its place but disabled, its title
    // naming the Locked tree (or the pinning trees and their source Cards); the lock line under
    // the actions says it in words and offers the lock panel. Reading, linking, the Table and
    // Reply are never gated.
    const writeOpts = (action, base = {}) => {
      if (state.stationPending) return { ...base, disabled: true, title: 'The selected coordinate is loading' };
      if (action === 'edit' && subject.connection && !subject.station.can_edit_card) {
        return { ...base, disabled: true, title: 'This Card is read-only here' };
      }
      if (subject.station?.is_filing === false && ['insert', 'move', 'delete'].includes(action)) {
        return { ...base, disabled: true, title: 'Open the Card at its Filing Coordinate to change its place in the tree' };
      }
      const gate = ZtLock.writeGate(card, action, effectiveLocks());
      return gate.allowed ? base : { ...base, disabled: true, title: gate.why, cls: [base.cls, 'gated'].filter(Boolean).join(' ') };
    };
    // The article is the physical index card; links and tools lie on the desk below it.
    // Back brings the card in from the left, forward from the right; one carried from the
    // search tray is already in the hand and just lands.
    // The card's actions (GUI-10): at most four at hand and the occasional ones in Card ▾, then a
    // rule and the actions of the tree it is read in. The bar lies right under the card and rides
    // on the reader's lower edge while the card is taller than the pane, so it is never out of reach.
    const cardMore = moreButton(() => {
      const parent = cardSubtreeChoice(card);
      return [
        [rootTree ? 'Style Card…' : 'Style…', () => openCardStyle(card), false,
          PORTABLE ? 'Styles are not available in a portable export' : !card.can_style_card || appearance.missing ? 'This Card cannot be styled here' : null],
        PORTABLE ? null : ['Dependency Lens', () => dependencyLens(card.address)],
        card.context === 'regular' ? ['Bridge report…', useBridgeReport, false, null,
          'Use one existing Bridge report as the distant slot’s first source; it is read only and no proposal is applied'] : null,
        mounted && station?.home_address ? ['Open at Home', () => excursion(station)] : null,
        parent ? ['Subtree…', () => parent.open(cardMore), false, parent.why] : null,
        station && !PORTABLE ? ['New Connection tree from this Card', () => treeFromCard(card)] : null,
        station && !PORTABLE && station.edge === 'root' && !untitledRoot(card)
          ? ['Clear title', () => clearRootTitle(card), false,
              (subject.connection && !subject.station.can_edit_card ? 'This Card is read-only here' : ZtLock.writeGate(card, 'edit', effectiveLocks()).why || null)] : null,
      ];
    }, 'Card ▾');
    const actionsDock = h('div', { class: 'actions dock', role: 'toolbar', 'aria-label': 'Card actions' },
      actionButton(spreads.has(card.address) ? 'On the Table ✓' : 'To the Table', 'p', () => toggleTable(card.address), {
        title: spreads.has(card.address) ? 'Put it back in the box' : 'Lay it on the Table beside the cards you are gathering (P: with every card it relates to)',
        cls: 'table-btn',
      }),
      isStudied(card) ? actionButton('Study', 's', () => study.open(card.address, undefined, { via: card.model?.head?.address }), {
        title: isUnit(card.model) ? 'Take the unit out onto the study desk: one station at a time, in the reading mode you chose' : 'Study the whole theory on the desk: orient, each main result after what it needs, connect, recall',
        cls: 'study-btn',
      }) : null,
      actionButton('Edit', 'e', editCard, writeOpts('edit', { primary: true })),
      card.workspace === 'agent' && ZtFeatures.allows(state.features, 'reply') ? actionButton('Reply', 'r', replyTo, {
        title: 'Answer this agent Card with a human Card: 印证, 反驳, 放宽, or 对应, then the Link back',
        cls: 'reply-btn',
      }) : null,
      cardMore,
      // The Card's own actions above, the actions of the tree it is read in after the rule.
      h('span', { class: 'act-sep', 'aria-hidden': 'true' }),
      ...(subject.connection ? stationTreeActions() : [
      actionButton('Direct', 'n', () => newCard('direct'), writeOpts('direct', { title: 'New direct successor' })),
      actionButton('Side', 'b', () => newCard('side'), regular ? writeOpts('side', { title: 'New side successor' }) : { disabled: true, title: 'Tree roots have no side successors' }),
      actionButton('Insert', 'i', insertCard, regular ? writeOpts('insert', { title: 'Insert a new card in this place; this card and its successors move down' }) : { disabled: true, title: 'Nothing goes before a tree root' }),
      moreButton([
        ['Move this Card', () => moveCard(), false, regular ? (writeOpts('move').title || null) : 'Tree roots cannot move'],
        PORTABLE ? null : ['New Connection tree from this Card', () => treeFromCard(card)],
        ['Delete Card', deleteCard, true, writeOpts('delete').title || null],
      ]),
      ]),
    );
    const arrival = state.landing ? ' landed' : nav.step < 0 ? ' from-back' : nav.step > 0 ? ' from-fwd' : '';
    const rootClass = card.context === 'tree-root' ? ' root' : '';
    state.landing = false;
    reader.replaceChildren(h('article', { class: 'card' + arrival + ' ' + card.kind + rootClass + (card.workspace === 'agent' ? ' agent-ws' : '') + (card.type && card.type !== 'idea' ? ' type-' + card.type + hubClass(card) : '') + (card.model ? ' in-model' : '') },
      card.model ? modelTabs(card) : null,
      card.type === 'hub' ? h('div', { class: 'guide-tab' + hubClass(card), title: `${(HUB_LEVELS[card.level] || {}).label || 'hub'} hub — ${(HUB_LEVELS[card.level] || {}).note || 'set its level with lv'}`, text: (HUB_LEVELS[card.level] || {}).label || 'hub' }) : null,
      h('header', { class: 'card-head' },
        h('div', { class: 'card-meta' },
          h('span', { class: 'kind-tag ' + card.kind, text: kindLabel }),
          card.kind === 'literature' ? shelfTag(card) : null,
          h('span', { class: 'ws-tag ' + card.workspace, title: `${wsLabel(card.workspace)} workspace — ${(WORKSPACES[card.workspace] || WORKSPACES.human).mcp}`, text: wsLabel(card.workspace) }),
          typeStamp(card.type, null, card.facet, card.emphasis, card.level, card.form),
          coordinateHead(card),
        ),
        card.hubs && card.hubs.length ? h('nav', { class: 'hub-climb', 'aria-label': 'Hubs that list this card' }, card.hubs.map((hub) => h('button', {
          class: 'hub-chip' + (HUB_LEVELS[hub.level] ? ' hub-' + hub.level : ''),
          title: `${hub.level || ''} hub ${hub.address} — ${hub.title}`,
          onclick: () => go(hub.address),
        }, h('span', { class: 'lvl', text: hub.level || 'hub' }), h('span', { class: 't' }, titleNodes(hub.title || hub.address))))) : null,
        // A Connection root written without a title is titled with its own handle: it reads as untitled (D2).
        untitledRoot(card) ? h('h1', { class: 'title untitled', title: 'This root has no title: Edit (e) to write one, or leave it empty' }, '(untitled)')
          : h('h1', { class: 'title' }, titleNodes(card.title || '(untitled)')),
        state.conn ? stationNote() : null,
        termFactsLine(card),
      ),
      md,
    ), actionsDock, state.unmappedStation ? h('p', { class: 'msg', role: 'status',
      text: 'The Map could not load for this coordinate.' }) : null, h('div', { class: 'card-tools' },
      isTheory(card.model) ? mathTools(card) : null,
      card.model && !(isTheory(card.model) && !card.model.parts.length) ? modelBoard(card) : null,
      isUnit(card.model) ? mathTools(card) : null,
      card.kind === 'literature' ? h('details', { class: 'biblio' },
        h('summary', { text: `BibTeX · ${card.citation_key}` }),
        h('pre', { text: card.bibtex })) : null,
      // Reasoning Reverse links and Term uses are two rows, as the generated `## Reverse links`
      // and `## Term uses` sections are (S11, #153, US040). A source that writes both forms sits
      // in both rows; a Card with no Term use shows the one row it always had.
      referredCount(card) ? [
        h('div', { class: 'section-label', text: `Referred by · ${referredCount(card)}` }),
        chipRow(referredBy(card), (link) => chip(link), referredCount(card), async () => referredBy(await cardWith(card, 'inbound'))),
      ] : null,
      // The generated Term uses fold to their count under a normal disclosure (S13, #156): the
      // explanation is the focus, and the uses lie folded beneath it until the reader opens them.
      // Their chips are laid out when the disclosure first opens (#242): a Term used by hundreds of
      // Cards costs nothing until the reader asks for them.
      termUseCount(card) ? h('details', {
        class: 'term-uses',
        ontoggle: async (event) => {
          const fold = event.currentTarget;
          if (!fold.open || fold.dataset.laid) return;
          fold.dataset.laid = '1';
          const uses = termUses(card).length < termUseCount(card) ? (await cardWith(card, 'inbound')).term_uses : termUses(card);
          fold.append(chipRow(uses, (link) => termUseChip(link)));
        },
      },
        h('summary', { class: 'section-label', text: `Term uses · ${termUseCount(card)}` })) : null,
      card.outbound.length ? [h('div', { class: 'section-label', text: `Links out · ${card.outbound.length}` }),
        chipRow(card.outbound, (link) => (link.form ?? link.kind) === 'term' ? termUseChip(link) : chip(link))] : null,
      state.conn ? connectionChips() : null,
      // One distant Card beside the neighbours, faint until focus or hover (S19, #108), and the
      // selected Bridge report's one-line status (S20, #112).
      card.context === 'regular' ? distantSlot('reader') : null,
      card.context === 'regular' ? bridgeStatusSlot() : null,
      h('nav', { class: 'cross-exits', 'aria-label': 'Crossing exits', hidden: exits.length === 0 },
        exits.map((exit) => crossingExitLink(exit, card))),
      card.context === 'tree-root' ? lockLine(card) : null,
      cardLockLine(card),
      h('details', {
        class: 'raw-toggle',
        // The stored text is read when the fold first opens (#255).
        ontoggle: async (event) => {
          const fold = event.currentTarget;
          if (!fold.open || fold.dataset.laid) return;
          fold.dataset.laid = '1';
          fold.append(h('pre', { text: card.text ?? (await cardWith(card, 'text')).text }));
        },
      }, h('summary', { text: 'Stored Markdown' })),
    ));
    applyCardAppearance($('.card-head', reader), appearance);
    reader.scrollTop = 0;
    // Paint the distant slot from the answer already read for this Card, and ask for one when the
    // read has none yet: the request resolves on its own and repaints only the slot. A tree root
    // is navigation and has no slot, so requestDistant asks nothing for it.
    paintDistant();
    setTimeout(() => { if (state.card === card) requestDistant(); }, 0);
  }

  /**
   * The model's members in build order (`build.order`: the main line from the setting, each
   * example beside its step, a shared part just before the first step that rests on it, then
   * the parts outside the build), each with its part fields and its `line`. A model read
   * without a build report keeps the order its Model Card names.
   */
  function buildOrder(model) {
    const order = model.build && model.build.order;
    if (!order) return model.parts;
    const byAddress = new Map(model.parts.map((part) => [part.address, part]));
    return order.map((entry) => ({ ...(byAddress.get(entry.address) || {}), ...entry }));
  }

  /**
   * The divider tabs along the top of a Model Card or Model part: the Model Card, then one tab
   * per part in build order, named by its facet. The open Card's tab stands up; core tabs are
   * inked, aside tabs are narrow and pale, a shared part's tab is dashed and marked ⧉, a
   * Derivation part's tab is a slim slip, and the parts outside the build stand apart.
   */
  function modelTabs(card) {
    const model = card.model;
    const head = model.head;
    const tab = (label, address, here, title, extra) => h(address ? 'button' : 'span', {
      class: 'model-tab' + (here ? ' here' : '') + (extra ? ' ' + extra : ''),
      title,
      onclick: address && !here ? () => go(address) : null,
    }, label);
    const tabs = [head
      ? tab('Model', head.address, head.address === card.address, `Model Card ${head.address} — ${head.title}`, 'head')
      : tab('Model', null, false, 'This part belongs to no model: file it under a Model Card, or link it from one', 'head missing')];
    // A long step may take a chain of Derivation parts: each tab names its place in the chain.
    const stepOf = new Map();
    for (const chain of (model.build && model.build.chains) || []) {
      if (chain.parts.length > 1) chain.parts.forEach((address, at) => stepOf.set(address, ` · derivation step ${at + 1} of ${chain.parts.length}`));
    }
    let apart = false;
    for (const part of buildOrder(model)) {
      const line = part.line || '';
      const extra = [part.emphasis, line, part.derivation ? 'derivation' : null,
        line === 'off' && !apart ? 'apart' : null].filter(Boolean).join(' ');
      if (line === 'off') apart = true;
      const where = (line === 'shared' ? ` · shared from ${part.home || 'another model'}`
        : line === 'side' ? ` · beside ${part.from}` : line === 'off' ? ' · outside the build' : '') + (stepOf.get(part.address) || '');
      tabs.push(tab(line === 'shared' ? ['⧉ ', ...titleNodes(facetLabel(part.facet))] : titleNodes(facetLabel(part.facet)), part.address, part.address === card.address,
        `${facetLabel(part.facet)}${part.emphasis ? ` (${part.emphasis})` : ''}${where} · ${part.address} — ${part.title}`, extra));
    }
    return scrollStrip(h('nav', { class: 'model-tabs', 'aria-label': 'Model structure' }, tabs), 'model-strip', '.model-tab.here');
  }

  /**
   * A row of tabs wider than its place: the ends fade where more tabs wait, and a chevron at each
   * such end slides the row by most of its width (GUI-13). The tab in force is brought into view.
   */
  function scrollStrip(row, cls, current) {
    const back = h('button', { class: 'strip-step back', type: 'button', 'aria-label': 'Earlier tabs', tabindex: '-1', text: '‹' });
    const ahead = h('button', { class: 'strip-step ahead', type: 'button', 'aria-label': 'Later tabs', tabindex: '-1', text: '›' });
    const wrap = h('div', { class: 'scroll-strip ' + cls }, back, row, ahead);
    const sync = () => {
      const max = row.scrollWidth - row.clientWidth;
      wrap.classList.toggle('more-before', row.scrollLeft > 1);
      wrap.classList.toggle('more-after', row.scrollLeft < max - 1);
    };
    const slide = (dir) => row.scrollBy({ left: dir * Math.max(80, row.clientWidth * 0.7), behavior: reduceMotion() ? 'auto' : 'smooth' });
    back.addEventListener('click', (event) => { event.stopPropagation(); slide(-1); });
    ahead.addEventListener('click', (event) => { event.stopPropagation(); slide(1); });
    row.addEventListener('scroll', sync, { passive: true });
    requestAnimationFrame(() => {
      const here = current ? row.querySelector(current) : null;
      if (here && (here.offsetLeft < row.scrollLeft || here.offsetLeft + here.offsetWidth > row.scrollLeft + row.clientWidth)) {
        row.scrollLeft = Math.max(0, here.offsetLeft - row.clientWidth / 3);
      }
      sync();
    });
    return wrap;
  }

  /** A part's title without a leading `facet：` its author wrote for the Folgezettel map. */
  const bareTitle = (title) => (title || '').replace(/^[^：:$]{1,10}[：:]\s*/, '') || title || '(untitled)';
  // An empirical or formal card's strip mark (docs/mockups/empirical-board.html &
  // docs/mockups/formal-board.html): dispatches strictly on badge.kind without fabricating verdicts.
  const empiricalBadge = (badge) => {
    if (!badge) return null;
    if (badge.kind === 'estimate') {
      const spread = badge.uncertainty
        ? (badge.uncertainty.startsWith('(') ? `标准误 ${badge.uncertainty.slice(1, -1)}` : badge.uncertainty)
        : '表中没有给出不确定性';
      const tip = [`值 ${badge.value}`, spread, badge.n ? `N = ${badge.n}` : null].filter(Boolean).join(' · ');
      return h('span', { class: 'mbn-stamp', title: tip }, badge.value,
        badge.uncertainty ? h('span', { class: 'u', text: ` ${badge.uncertainty}` }) : null, badge.stars || null);
    }
    if (badge.kind === 'table') return h('span', { class: 'mbn-grid', title: 'A source table', text: `▦ ${badge.columns} 列 × ${badge.rows} 行` });
    if (badge.kind === 'result') {
      const parts = [badge.label, badge.scope, badge.justification].filter(Boolean);
      if (!parts.length) return null;
      return h('span', { class: 'mbn-stamp formal-result', title: parts.join(' · ') },
        badge.label ? h('span', { class: 'f-label', text: badge.label }) : null,
        badge.scope ? h('span', { class: 'u', text: ` · ${badge.scope}` }) : null,
        badge.justification ? h('span', { class: 'u', text: ` · ${badge.justification}` }) : null);
    }
    if (badge.kind === 'criterion') return h('span', { class: 'mbn-grid formal-criterion', title: 'Solution criterion', text: badge.label || '判据' });
    if (badge.kind === 'calibration') {
      const text = badge.external ? `${badge.params} 参数 · ${badge.external} 外部估计` : `${badge.params} 参数`;
      return h('span', { class: 'mbn-grid formal-cal', title: 'Model calibration', text });
    }
    if (badge.kind === 'experiment') {
      const text = badge.case ? `数值 · ${badge.case}` : '数值实验';
      return h('span', { class: 'mbn-grid formal-exp', title: 'Numerical experiment (not an analytic theorem)', text });
    }
    if (badge.kind === 'variant') {
      const text = badge.label ? `变体 · ${badge.label}` : '变体';
      return h('span', { class: 'mbn-grid formal-var', title: 'Model variant / regime', text });
    }
    return null;
  };

  /**
   * What a Link says, read by ZT from the words its author wrote before it (mirrors
   * `RelationKind` in src/model.rs): how it reads from the Card that writes it (`fwd`) and
   * from the Card it names (`back`). Only `rests-on` decides where a part lies on the board.
   */
  const KINDS = {
    'rests-on': { fwd: 'rests on', back: 'carries' },
    illustrates: { fwd: 'illustrates', back: 'illustrated by' },
    contrasts: { fwd: 'contrasts with', back: 'contrasted by' },
    relaxes: { fwd: 'relaxes', back: 'relaxed by' },
    corresponds: { fwd: 'corresponds to', back: 'mirrored by' },
    objects: { fwd: 'objects to', back: 'objected to by' },
    specializes: { fwd: 'specializes', back: 'specialized by' },
    refers: { fwd: 'refers to', back: 'referred to by' },
  };
  const kindOf = (relation) => (KINDS[relation.kind] ? relation.kind : 'rests-on');

  /**
   * The model on the desk below its card. The Model Card is the way in; its parts lie below
   * as small index cards, each under the parts it rests on, with a thread for every relation:
   * a `rests on` thread runs down to the part that rests on it, and every other kind
   * (illustrates, contrasts, relaxes, corresponds, objects, refers) is a dashed arc beside the
   * two cards, named by its kind. The board is laid out for a reader's attention: the open part
   * is lifted and fully titled, the parts it relates to stay inked with their threads drawn and
   * their reasons listed, core parts stay legible, and every other part recedes to its label.
   * On the Model Card itself, the core parts lead. Loose parts lie apart in a tray. Below, the
   * Cards outside the model that the open Card relates to, and the other models a shared part
   * serves, keep the model open to the rest of the slip-box. One pass over the parts.
   */
  function modelBoard(card) {
    const model = card.model;
    if (!model.head) {
      return h('div', { class: 'model-issues' }, model.issues.map((issue) => h('p', { text: issue })));
    }
    // A model laid out in chapters, or too large for rows by depth, is shown in blocks (#200).
    if (model.blocks && model.blocks.length > 1 && (model.blocks[0].chaptered || model.parts.length > 20)) return blockBoard(card, model);
    const parts = model.parts;
    const here = card.address;
    const onHead = here === model.head.address;
    // A Derivation part carries a step between two parts: on the board it is that thread, made
    // visible; a chain of them is the thread in several short lengths.
    const derivations = new Set(((model.build && model.build.order) || []).filter((entry) => entry.derivation).map((entry) => entry.address));
    const order = new Map(parts.map((part, at) => [part.address, at]));
    const facetOf = new Map(parts.map((part) => [part.address, part.facet]));
    const loose = new Set(model.loose || []);
    const relations = (model.relations || []).filter((r) => order.has(r.from) && order.has(r.to));
    const restsOn = new Map(parts.map((part) => [part.address, []]));
    const supports = new Map(parts.map((part) => [part.address, []]));
    const besides = new Map(parts.map((part) => [part.address, []]));
    for (const relation of relations) {
      if (kindOf(relation) === 'rests-on') {
        restsOn.get(relation.from).push(relation);
        supports.get(relation.to).push(relation);
      } else {
        besides.get(relation.from).push(relation);
        besides.get(relation.to).push(relation);
      }
    }

    // Depth: one row below the deepest part a part rests on; a Link that closes a cycle is
    // left out of the depth (its thread is still drawn). Other kinds leave the rows alone.
    const depth = new Map();
    const visiting = new Set();
    const depthOf = (address) => {
      if (depth.has(address)) return depth.get(address);
      visiting.add(address);
      let d = 0;
      for (const relation of restsOn.get(address)) {
        if (!visiting.has(relation.to)) d = Math.max(d, depthOf(relation.to) + 1);
      }
      visiting.delete(address);
      depth.set(address, d);
      return d;
    };
    const rows = [];
    for (const part of parts) {
      if (!loose.has(part.address)) (rows[depthOf(part.address)] ||= []).push(part);
    }
    // Within a row, a part sits under the parts it rests on (their mean slot), else in the
    // order its Model Card names it.
    const slot = new Map();
    for (const row of rows.filter(Boolean)) {
      const key = (part) => {
        const xs = restsOn.get(part.address).map((r) => slot.get(r.to)).filter((x) => x !== undefined);
        return xs.length ? xs.reduce((a, b) => a + b, 0) / xs.length : (order.get(part.address) + 0.5) / parts.length;
      };
      const keys = new Map(row.map((part) => [part.address, key(part)]));
      row.sort((a, b) => keys.get(a.address) - keys.get(b.address) || order.get(a.address) - order.get(b.address));
      row.forEach((part, at) => slot.set(part.address, (at + 0.5) / row.length));
    }

    // Attention: what the reader has open, what it relates to, what its author called core.
    const near = new Set();
    if (!onHead) {
      for (const r of restsOn.get(here) || []) near.add(r.to);
      for (const r of supports.get(here) || []) near.add(r.from);
      for (const r of besides.get(here) || []) near.add(r.from === here ? r.to : r.from);
    }
    const level = (part) => {
      if (part.address === here) return 'here';
      if (onHead) {
        if (part.emphasis === 'core') return 'near';
        return part.emphasis === 'aside' ? 'far' : 'mid';
      }
      if (near.has(part.address)) return 'near';
      return part.emphasis === 'core' ? 'mid' : 'far';
    };
    const isHot = (relation) => (onHead
      ? level(parts[order.get(relation.from)]) === 'near' && level(parts[order.get(relation.to)]) === 'near'
      : relation.from === here || relation.to === here);

    const slips = new Map();
    const slip = (part) => {
      const at = level(part);
      // A part its Model Card took in by a Link, filed elsewhere in the slip-box.
      const joined = part.filed === false;
      const also = (part.also || []).map((other) => other.address).join(', ');
      const node = h(part.address === here ? 'div' : 'button', {
        class: `mb-slip ${at}${part.emphasis ? ' ' + part.emphasis : ''}${joined ? ' joined' : ''}${also ? ' shared' : ''}${derivations.has(part.address) ? ' derivation' : ''}`,
        title: `${facetLabel(part.facet)}${part.emphasis ? ` · ${part.emphasis}` : ''} · ${part.address}${joined ? ' (filed elsewhere, joined by Link)' : ''}${also ? `\nalso in ${also}` : ''}\n${part.title}`,
        'aria-current': part.address === here ? 'true' : null,
        dataset: { at: part.address },
        onclick: part.address === here ? null : () => go(part.address),
      },
        h('span', { class: 'mb-facet' }, titleNodes(facetLabel(part.facet))),
        h('span', { class: 'mb-title' }, titleNodes(bareTitle(part.title))),
      );
      slips.set(part.address, node);
      return node;
    };
    const headSlip = h(onHead ? 'div' : 'button', {
      class: 'mb-head' + (onHead ? ' here' : ''),
      title: `Model Card ${model.head.address}\n${model.head.title}`,
      onclick: onHead ? null : () => go(model.head.address),
    }, h('span', { class: 'mb-facet', text: 'Model' }), h('span', { class: 'mb-title' }, titleNodes(model.head.title)));

    const threads = svg('svg', { class: 'mb-threads', 'aria-hidden': 'true' });
    const board = h('div', { class: 'model-board' + (onHead ? ' on-head' : '') },
      threads,
      headSlip,
      rows.filter(Boolean).map((row) => h('div', { class: 'mb-row' + (row.length > 3 ? ' wide' : '') }, row.map(slip))),
      loose.size ? h('div', { class: 'mb-loose' },
        h('span', { class: 'mb-tray', text: 'Loose', title: 'Parts that relate to no other part of the model' }),
        parts.filter((part) => loose.has(part.address)).map(slip)) : null,
    );
    // A `rests on` thread runs from a part down to the parts that rest on it; any other kind,
    // or a Link against the grain, is an arc beside the two cards. Faint threads first, so the
    // ones that matter now lie on top.
    const draw = () => {
      const box = board.getBoundingClientRect();
      if (!box.width) return;
      threads.setAttribute('width', box.width);
      threads.setAttribute('height', box.height);
      threads.setAttribute('viewBox', `0 0 ${box.width} ${box.height}`);
      threads.replaceChildren();
      const place = (address) => {
        const r = slips.get(address)?.getBoundingClientRect();
        return r && { l: r.left - box.left, r: r.right - box.left, t: r.top - box.top, b: r.bottom - box.top, x: r.left - box.left + r.width / 2, y: r.top - box.top + r.height / 2 };
      };
      const drawn = relations
        .filter((r) => !loose.has(r.from) && !loose.has(r.to))
        .map((r) => ({ r, hot: isHot(r) }))
        .sort((a, b) => Number(a.hot) - Number(b.hot));
      for (const { r, hot } of drawn) {
        const kind = kindOf(r);
        const from = place(r.to);
        const to = place(r.from);
        if (!from || !to) continue;
        let d;
        let tip;
        let mark = null;
        if (kind === 'rests-on' && from.b + 4 <= to.t) {
          const mid = (from.b + to.t) / 2;
          d = `M ${from.x} ${from.b} C ${from.x} ${mid}, ${to.x} ${mid}, ${to.x} ${to.t - 2}`;
          tip = `M ${to.x - 3.5} ${to.t - 7} L ${to.x} ${to.t - 2} L ${to.x + 3.5} ${to.t - 7}`;
        } else {
          const side = Math.max(from.r, to.r) + 16;
          d = `M ${from.r} ${from.y} C ${side} ${from.y}, ${side} ${to.y}, ${to.r + 2} ${to.y}`;
          tip = `M ${to.r + 7} ${to.y - 3.5} L ${to.r + 2} ${to.y} L ${to.r + 7} ${to.y + 3.5}`;
          mark = { x: side - 4, y: (from.y + to.y) / 2 };
        }
        const group = svg('g', { class: 'mb-thread' + (kind === 'rests-on' ? '' : ' beside kind-' + kind) + (hot ? ' hot' : '') });
        const hit = svg('path', { d, class: 'hit' });
        const label = svg('title', {});
        label.textContent = `${facetLabel(facetOf.get(r.from))} ${KINDS[kind].fwd} ${facetLabel(facetOf.get(r.to))}: ${r.note}`;
        hit.append(label);
        group.append(svg('path', { d, class: 'line' }), svg('path', { d: tip, class: 'tip' }), hit);
        if (mark && hot && kind !== 'rests-on') {
          const word = svg('text', { x: mark.x, y: mark.y, class: 'word' });
          word.textContent = KINDS[kind].fwd;
          group.append(word);
        }
        threads.append(group);
      }
    };
    const scheduleDraw = onNextFrame(draw);
    setTimeout(scheduleDraw);
    new ResizeObserver(scheduleDraw).observe(board);

    // The reasons behind the open part's relations, in its own and its neighbours' words:
    // what it rests on, what rests on it, then its other relations.
    const rank = { up: 0, down: 1, side: 2 };
    const reasons = onHead ? [] : relations
      .filter((r) => r.from === here || r.to === here)
      .map((r) => {
        const kind = kindOf(r);
        const forward = r.from === here;
        return {
          way: kind === 'rests-on' ? (forward ? 'up' : 'down') : 'side',
          at: forward ? r.to : r.from,
          note: r.note,
          label: forward ? KINDS[kind].fwd : KINDS[kind].back,
        };
      })
      .sort((a, b) => rank[a.way] - rank[b.way]);
    const glyph = { up: '↑', down: '↓', side: '↔', in: '←', out: '→' };

    // Beyond the model: the Cards outside it that the open Card links or is linked by,
    // announced kinds first, the plain references after.
    const focus = onHead ? model.head.address : here;
    const beyond = (model.neighbours || [])
      .filter((n) => (n.way === 'in' ? n.to : n.from) === focus)
      .map((n, at) => ({ n, at }))
      .sort((a, b) => Number(a.n.kind === 'refers') - Number(b.n.kind === 'refers') || a.at - b.at)
      .map(({ n }) => n);
    const outsideRow = (n) => {
      const kind = KINDS[n.kind] ? n.kind : 'refers';
      return h('button', {
        class: 'mb-reason beyond ' + n.way + (kind === 'refers' ? ' plain' : ''),
        onclick: () => go(n.card.address),
        title: `${n.card.address} — ${n.card.title}\n${n.note}`,
      },
        h('span', { class: 'way', text: glyph[n.way] }),
        h('span', { class: 'mb-kind', text: n.way === 'out' ? KINDS[kind].fwd : KINDS[kind].back }),
        h('span', { class: 'note' }, titleNodes(n.card.title || n.card.address),
          n.card.type !== 'idea' ? typeStamp(n.card.type, null, n.card.facet, null, n.card.level, n.card.form) : null),
      );
    };
    const shown = beyond.slice(0, 6);
    const folded = beyond.slice(6);
    const others = onHead ? [] : (model.models || []).slice(1);
    const kept = parts.length - loose.size;
    return [
      h('div', { class: 'section-label', text: [
        `Model · ${parts.length} part${parts.length === 1 ? '' : 's'}`,
        relations.length ? `${relations.length} relation${relations.length === 1 ? '' : 's'}` : null,
        loose.size && kept ? `${loose.size} loose` : null,
        model.discussion ? `discussed by ${model.discussion}` : null,
      ].filter(Boolean).join(' · ') }),
      others.length ? h('div', { class: 'mb-also' },
        h('span', { class: 'mb-tray', text: 'Also in' }),
        others.map((other) => h('button', { class: 'chip', title: `Model Card ${other.address}`, onclick: () => go(other.address) }, titleNodes(other.title || other.address)))) : null,
      board,
      reasons.length ? h('div', { class: 'mb-reasons', 'aria-label': 'Why this part relates to the others' },
        reasons.map((reason) => h('button', { class: 'mb-reason ' + reason.way, onclick: () => go(reason.at), title: `${reason.label} ${reason.at}` },
          h('span', { class: 'way', text: glyph[reason.way] }),
          h('span', { class: 'mb-kind', text: reason.label }),
          h('span', { class: 'note' }, h('span', { class: 'mb-facet' }, titleNodes(facetLabel(facetOf.get(reason.at)))), ' ', titleNodes(reason.note)),
        ))) : null,
      beyond.length ? h('div', { class: 'mb-reasons mb-beyond', 'aria-label': 'Cards outside the model' },
        h('div', { class: 'mb-tray', text: `Beyond the model · ${beyond.length}` }),
        shown.map(outsideRow),
        folded.length ? h('details', { class: 'mb-more' },
          h('summary', { text: `+${folded.length} more` }),
          folded.map(outsideRow)) : null) : null,
      model.issues && model.issues.length ? h('div', { class: 'model-issues', title: 'A part that belongs to no model' },
        model.issues.map((issue) => h('p', { text: issue }))) : null,
      buildFaults(model),
    ];
  }

  // An element's layout position inside an ancestor: offsets summed up the offsetParent chain, so
  // neither a running transform nor the page's scroll changes it.
  // The smallest scale a Model Board's cards are drawn at: below it the station text stops being
  // readable, so a wider tree scrolls sideways instead (GUI-13).
  const MIN_BOARD_SCALE = 0.72;
  const offsetIn = (el, root) => {
    let top = 0;
    let left = 0;
    for (let at = el; at && at !== root; at = at.offsetParent) { top += at.offsetTop; left += at.offsetLeft; }
    return { top, left };
  };
  // Where each card last stood, so a card that moves is seen to move (object permanence).
  const blockRects = new Map();
  const readRefers = () => { try { return localStorage.getItem('zt-refers-edges') === 'on'; } catch { return false; } };
  let refersOn = readRefers();
  // The two-block view of one pair of blocks, while it is open: { head, from_block, to_block, kind, cards }.
  let bridgeOpen = null;
  // The shelf of a block that is no chapter (共用 or 旁注) opened on the Model Card: { head, id }.
  let shelfOpen = null;
  // The tallest board, as a share of its width, before plain stations shrink to tabs.
  const TALL = 1.15;
  // Card sizes in the model network, by attention level.
  const NET = { near: { w: 124, h: 74 }, support: { w: 124, h: 74 }, focus: { w: 176, h: 96 }, far: { w: 44, h: 30 } };
  // Blocks that are no chapter: the parts shared from other models (before the setting) and the
  // asides filed under the Model Card (last). Drawn as small tabs, named by these short names.
  const PLAIN = { shared: '共用', aside: '旁注' };
  // The most page flags one edge of a card carries; the rest fold into a `+N` flag.
  const FLAGS = 4;

  /**
   * The model board (#200–#202; docs/model-board-blocks-proposal.md, §9): a cork board, read top to
   * bottom, with the owner's two forms. Between blocks, a transit map: each block's card hangs below
   * its station, under the earlier block it rests on most; the Links between blocks are uniform
   * lines from station to station, with smooth bends, a line that skips layers taking a free
   * corridor between the cards; the tree's lines and the forward faults (red) always, the open or
   * pointed block's own lines inked. Pointing at a line lists its Card pairs; clicking it lays the
   * two blocks side by side. Inside a block, nesting and flags: below the board the open block close
   * up, its cards tucked under its chapter card in a cascade that shows each one's top strip, the
   * open Card pulled out in full with page flags on its edges (left: the blocks it rests on; right:
   * the blocks that rest on it), a proof cascading under its result. The open block is lifted; its
   * neighbours and two closest blocks stay cards; every other block shrinks to a tab. Colour only
   * where there is state: the open block's station (the pointer's colour) and the faults.
   */
  function blockBoard(card, model) {
    const blocks = model.blocks;
    const here = card.address;
    const onHead = here === model.head.address;
    // The open Card's block: the one whose head is the longest prefix of its address (as on the
    // server), else the one that lists it as a child, proof step, or descendant (边界/例示, M3).
    const allKidsOf = (c) => {
      const seen = new Set();
      const out = [];
      for (const at of [...((c.proof && c.proof.addresses) || []), ...(c.descendants || [])]) {
        if (!seen.has(at)) { seen.add(at); out.push(at); }
      }
      return out;
    };
    const holds = (b) => b.children.some((c) => c.address === here || allKidsOf(c).includes(here));
    const byPrefix = blocks
      .filter((b) => !PLAIN[b.kind] && (b.head === here || here.startsWith(b.head + '|')))
      .sort((a, b) => b.head.length - a.head.length)[0];
    if (shelfOpen && (shelfOpen.head !== model.head.address || !onHead)) shelfOpen = null;
    const shelf = shelfOpen ? blocks.find((b) => b.id === shelfOpen.id && PLAIN[b.kind]) || null : null;
    const open = onHead ? shelf : (byPrefix || blocks.find(holds) || null);
    // A tab of a block that is no chapter opens its shelf in place: its head is the Model Card.
    const openBlock = (b) => {
      if (!PLAIN[b.kind]) return go(b.head);
      shelfOpen = open && open.id === b.id ? null : { head: model.head.address, id: b.id };
      if (onHead) paintReader();
      else go(model.head.address);
    };
    const edges = model.block_edges || [];
    const layoutFor = (hover) => ZtLayout.blockLayout(blocks, edges, open && open.id, { refers: refersOn, focusOnly: true, backbone: true, hover });
    const layout = layoutFor(null);
    const tree = ZtLayout.blockTree(blocks, edges);
    const unanchored = new Set(layout.unanchored);
    const level = new Map(layout.trays.map((t) => [t.id, t.level]));
    const index = new Map(blocks.map((b, i) => [b.id, i]));
    const partOf = new Map(model.parts.map((p) => [p.address, p]));
    const nameOf = (id) => {
      const b = blocks[index.get(id)];
      return b ? (PLAIN[b.kind] || splitFacetColon(facetLabel(b.facet))[0]) : id;
    };
    // A block's short name: a chapter by its number, the rest by their name; a name several blocks
    // share (a flat model's 推导, 推导, ...) counts them in reading order: 推导1, 推导2.
    const seen = new Map();
    const ordinal = new Map();
    for (const b of blocks) {
      const name = nameOf(b.id);
      seen.set(name, (seen.get(name) || 0) + 1);
      ordinal.set(b.id, seen.get(name));
    }
    const shortName = (id) => {
      const name = nameOf(id);
      const m = name.match(/^第\s*(\d+)\s*章$/);
      return m ? m[1] : seen.get(name) > 1 ? `${name}${ordinal.get(id)}` : name;
    };
    // A facet as a card's header: `结果：最优性` reads `结果 · 最优性`.
    const headLabel = (facet) => {
      const parts = splitFacetColon(facetLabel(facet));
      return parts.length === 2 ? `${parts[0].trim()} · ${parts[1].trim()}` : parts[0];
    };
    const cardName = (at) => {
      const p = partOf.get(at);
      return p ? `${headLabel(p.facet)} — ${bareTitle(p.title)}` : at;
    };
    // The two-block view stays open while the reader moves among its own Cards.
    if (bridgeOpen && (bridgeOpen.head !== model.head.address || !bridgeOpen.cards.includes(here))) bridgeOpen = null;
    const bridgeEdge = bridgeOpen
      ? edges.find((e) => e.from_block === bridgeOpen.from_block && e.to_block === bridgeOpen.to_block && e.kind === bridgeOpen.kind)
      : null;
    if (bridgeOpen && !bridgeEdge) bridgeOpen = null;
    // The blocks that hold a hit of the last search get a mark on their tab; nothing moves.
    const found = finder.hits();
    const holdsHit = (b) => found.size > 0 && (found.has(b.head) || b.children.some((c) => found.has(c.address) || allKidsOf(c).some((at) => found.has(at))));
    const isUp = (e) => e.kind === 'rests-on' && index.get(e.from_block) < index.get(e.to_block);

    // A block's page flags: the blocks it rests on (left) and the blocks that rest on it (right),
    // each with its Links between the two blocks, in reading order.
    const flagsOf = (id) => {
      const sides = { left: new Map(), right: new Map() };
      for (const e of edges) {
        if (!refersOn && e.kind === 'refers') continue;
        const side = e.from_block === id ? 'left' : e.to_block === id ? 'right' : null;
        if (!side || e.from_block === e.to_block) continue;
        const other = side === 'left' ? e.to_block : e.from_block;
        const flag = sides[side].get(other) || { block: other, count: 0, edges: [], up: false };
        flag.count += e.count;
        flag.edges.push(e);
        flag.up ||= isUp(e);
        sides[side].set(other, flag);
      }
      const order = (m) => [...m.values()].sort((a, b) => index.get(a.block) - index.get(b.block));
      return { left: order(sides.left), right: order(sides.right) };
    };

    const nodes = new Map();
    const pairsCard = h('div', { class: 'mbk-pairs', role: 'dialog', 'aria-label': 'The Links between two blocks' });
    let board = null;
    // Pointing at a card or a flag lifts the cards it links and dims the rest.
    const lift = (ids) => {
      board.classList.add('pointing');
      for (const [id, node] of nodes) node.classList.toggle('linked', ids.has(id));
    };
    const unlift = () => {
      board.classList.remove('pointing');
      for (const node of nodes.values()) node.classList.remove('linked');
    };
    const openBridge = (flag) => {
      const edge = flag.edges.find((e) => e.kind === 'rests-on') || flag.edges[0];
      const cards = [here, ...(edge.pairs || []).flatMap((p) => [p.from, p.to]), ...[edge.from_block, edge.to_block].map((id) => blocks[index.get(id)].head)];
      bridgeOpen = { head: model.head.address, from_block: edge.from_block, to_block: edge.to_block, kind: edge.kind, cards };
      paintReader();
    };
    // The Card pairs behind one flag, beside it: one row per Card that writes the Links.
    let hideTimer = 0;
    const hidePairs = () => {
      clearTimeout(hideTimer);
      hideTimer = setTimeout(() => { pairsCard.classList.remove('shown'); unlift(); }, 220);
    };
    pairsCard.addEventListener('mouseenter', () => clearTimeout(hideTimer));
    pairsCard.addEventListener('mouseleave', hidePairs);
    const showPairs = (flag, from, to, point) => {
      clearTimeout(hideTimer);
      lift(new Set([from, to]));
      const byFrom = new Map();
      for (const e of flag.edges) for (const p of e.pairs || []) (byFrom.get(p.from) || byFrom.set(p.from, []).get(p.from)).push([p.to, e.kind]);
      const rows = [...byFrom.entries()].slice(0, 6);
      const more = byFrom.size - rows.length;
      pairsCard.replaceChildren(...[
        h('div', { class: 'mbk-pairs-head' },
          h('b', {}, titleNodes(nameOf(from))), ' rests on ', h('b', {}, titleNodes(nameOf(to))),
          h('span', { class: 'mbk-count', text: ` · ${flag.count} Link${flag.count === 1 ? '' : 's'}` })),
        flag.up ? h('p', { class: 'mbk-pairs-fault', text: 'Forward: this block rests on a later one. File the premise before it, or move the Card that rests on it after the premise.' }) : null,
        h('ul', {}, rows.map(([at, tos]) => h('li', {},
          h('button', { class: 'mbk-pairs-from', onclick: () => go(at), title: at }, titleNodes(cardName(at))),
          tos.map(([to2, kind]) => h('button', { class: 'mbk-pairs-to', onclick: () => go(to2), title: `${(KINDS[kind] || KINDS.refers).fwd} ${to2}` }, h('span', { class: 'arrow', text: '→' }), titleNodes(cardName(to2))))))),
        more > 0 ? h('p', { class: 'mbk-pairs-more', text: `+${more} more Card${more === 1 ? '' : 's'}` }) : null,
        h('button', { class: 'mbk-pairs-open', onclick: () => openBridge(flag) }, 'Lay the two blocks side by side'),
      ].filter(Boolean));
      const width = Math.min(320, board.clientWidth - 24);
      pairsCard.style.width = `${width}px`;
      pairsCard.style.left = `${Math.min(board.clientWidth - width - 8, Math.max(8, point.x + 14))}px`;
      pairsCard.style.top = `${Math.max(0, point.y - 16)}px`;
      pairsCard.classList.add('shown');
    };
    // The models that import a block of this one (#210): `model.lent` names each borrower's roots.
    const lentOf = (b) => {
      if (PLAIN[b.kind]) return [];
      const cards = new Set([b.head, ...b.children.flatMap((c) => [c.address, ...((c.proof && c.proof.addresses) || [])])]);
      return (model.lent || []).filter((l) => l.roots.some((at) => cards.has(at)));
    };
    const showBorrowers = (list, point) => {
      clearTimeout(hideTimer);
      pairsCard.replaceChildren(
        h('div', { class: 'mbk-pairs-head' }, h('b', { text: `引入 by ${list.length} model${list.length === 1 ? '' : 's'}` })),
        h('ul', {}, list.map((l) => h('li', {},
          h('button', { class: 'mbk-pairs-from', onclick: () => go(l.model), title: l.model }, titleNodes(bareTitle(l.title) || l.model)),
          l.roots.map((at) => h('span', { class: 'mbk-pairs-to', title: at }, h('span', { class: 'arrow', text: '⧉' }), titleNodes(cardName(at))))))));
      const width = Math.min(320, board.clientWidth - 24);
      pairsCard.style.width = `${width}px`;
      pairsCard.style.left = `${Math.min(board.clientWidth - width - 8, Math.max(8, point.x + 14))}px`;
      pairsCard.style.top = `${Math.max(0, point.y - 16)}px`;
      pairsCard.classList.add('shown');
    };
    // ---- the board: one card (or tab) per block, hanging below its station ----
    const sizeOf = (id) => {
      const b = blocks[index.get(id)];
      return PLAIN[b.kind] ? NET.far : NET[level.get(id)] || NET.near;
    };
    // An empirical chapter's headline on its closed card: its first estimate, and how many lie under it.
    const headline = (b) => {
      const estimates = b.children.filter((c) => c.badge && c.badge.kind === 'estimate');
      if (!estimates.length) return null;
      return h('span', { class: 'mbn-headline' }, empiricalBadge(estimates[0].badge),
        h('span', { class: 'mbn-headline-n', text: `${estimates.length} 个估计` }));
    };
    for (const b of blocks) {
      const lv = PLAIN[b.kind] ? 'far' : level.get(b.id);
      const isOpen = open && b.id === open.id;
      const fault = () => (unanchored.has(b.id)
        ? h('span', { class: 'mbk-fault', text: '!', title: `Unanchored: nothing in ${nameOf(b.id)} rests on an earlier block. Add a 依赖 line from its chapter card to the chapter it builds on.` })
        : null);
      // A block other models import carries a flag: how many; pointing at it or clicking it lists them.
      const lent = lentOf(b);
      const lentFlag = () => {
        if (!lent.length) return null;
        const flag = h('button', {
          class: 'mbn-lent', text: `⧉ ${lent.length}`,
          title: `引入 by ${lent.map((l) => l.model).join(', ')}`,
          onclick: (event) => { event.stopPropagation(); const r = offsetIn(flag, board); showBorrowers(lent, { x: r.left + r.width, y: r.top }); },
        });
        flag.addEventListener('mouseenter', () => { const r = offsetIn(flag, board); showBorrowers(lent, { x: r.left + r.width, y: r.top }); });
        flag.addEventListener('mouseleave', hidePairs);
        return flag;
      };
      // A tab: the block's short name. A card shrunk to a tab on a tall board shows the same.
      const asTab = () => [h('span', { class: 'mbn-num' }, titleNodes(shortName(b.id))), fault(), lentFlag()];
      const full = PLAIN[b.kind] ? b.title : `${facetLabel(b.facet)} — ${bareTitle(b.title)}`;
      const flags = flagsOf(b.id);
      const compactSub = (splitFacetColon(facetLabel(b.facet))[1] || '').trim();
      const tabText = PLAIN[b.kind] || (lv === 'focus' ? headLabel(b.facet) : (compactSub ? `${shortName(b.id)} · ${compactSub}` : shortName(b.id)));
      const node = h('div', {
        class: `mbn-node level-${lv}` + (isOpen ? ' open' : '') + (b.head === here ? ' here' : '') + (unanchored.has(b.id) ? ' unanchored' : '') + (holdsHit(b) ? ' found' : ''),
        dataset: { block: b.id, at: b.head },
        role: 'button', tabindex: '0',
        title: `${b.part ? b.part + ' · ' : ''}${full}${b.members > 1 ? ` · ${b.members} 张` : ''}${holdsHit(b) ? ' · holds a search hit' : ''}`,
        onclick: () => openBlock(b),
        onkeydown: (event) => { if (event.key === 'Enter') openBlock(b); },
      },
        lv === 'far'
          ? asTab()
          : [
            h('span', { class: 'mbn-head' },
              h('span', { class: 'mbn-tab' }, titleNodes(tabText)),
              fault()),
            h('span', { class: 'mbn-title' }, titleNodes(bareTitle(b.title))),
            headline(b),
            lentFlag(),
          ]);
      // Blocks with a concrete head Card carry that Card's style.
      const head = b.head && !PLAIN[b.kind] ? b.head : null;
      node.zt = { level: lv, head, full: lv === 'far' ? null : [...node.childNodes], tab: lv === 'far' ? null : asTab() };
      styleBlockTile(node);
      node.style.setProperty('--tilt', `${ZtLayout.tilt(b.head)}deg`);
      // Pointing at a card draws its own lines and lifts every card it is linked with.
      const linked = new Set([b.id, ...(flags ? [...flags.left, ...flags.right].map((f) => f.block) : [])]);
      node.addEventListener('mouseenter', () => { clearTimeout(hideTimer); lift(linked); if (drawnFor !== b.id) draw(b.id); });
      node.addEventListener('mouseleave', () => { if (!pairsCard.classList.contains('shown')) { unlift(); if (drawnFor != null) draw(null); } });
      nodes.set(b.id, node);
    }
    const unread = [...nodes.values()].map((node) => node.zt.head).filter((at) => at && needsSummary(at));
    if (unread.length) hydrateNodes(unread).then(() => {
      for (const node of nodes.values()) if (node.isConnected) styleBlockTile(node);
    }).catch(fail);

    function styleBlockTile(node) {
      const at = node.zt.head;
      const summary = at === card.address ? card : at ? lookupNode(at) : null;
      if (summary) applyCardAppearance(node, cardAppearance(summary));
    }
    // The lines lie under the cards and the stations over them, all on one layer, scaled as a whole
    // when the tree is wider than the board.
    const lines = svg('svg', { class: 'mbk-ribbons mbn-lines', 'aria-hidden': 'true' });
    const stations = svg('svg', { class: 'mbn-stations', 'aria-hidden': 'true' });
    const layer = h('div', { class: 'mbn-layer' }, lines, [...nodes.values()], stations);
    const net = h('div', { class: 'mbn-net' }, layer);
    // The net never shrinks below a readable scale: a wider tree scrolls sideways in its own
    // scroller, and the expand button lifts the whole board above the page to read it at full size.
    const scroller = h('div', { class: 'mbn-scroll' }, net);

    // The strip: the parts and their blocks in reading order; the open block's tab pulled out.
    const segments = [];
    for (const b of blocks) {
      const last = segments[segments.length - 1];
      if (!last || (b.part || null) !== last.part) segments.push({ part: b.part || null, blocks: [b] });
      else last.blocks.push(b);
    }
    const strip = h('nav', { class: 'mbn-strip', 'aria-label': 'Blocks of the model, in reading order', tabindex: '0' },
      segments.map((s) => h('div', { class: 'mbn-seg' + (s.part ? '' : ' plain') },
        s.part ? h('span', { class: 'mbn-seg-name', text: s.part }) : null,
        h('span', { class: 'mbn-ticks' }, s.blocks.map((b) => {
          const tick = h('button', {
            class: 'mbn-tick' + (open && b.id === open.id ? ' open' : '') + (unanchored.has(b.id) ? ' fault' : '') + (holdsHit(b) ? ' found' : ''),
            title: PLAIN[b.kind] ? b.title : `${facetLabel(b.facet)} — ${b.title}`,
            onclick: () => openBlock(b),
          }, titleNodes(shortName(b.id)));
          tick.dataset.block = b.id;
          return tick;
        })))));
    // Keys: ↓/→ the next block, ↑/← the previous one, Enter the tab with the keyboard focus, Esc or
    // Home back to the Model Card.
    strip.addEventListener('keydown', (event) => {
      const at = open ? index.get(open.id) : -1;
      const step = event.key === 'ArrowDown' || event.key === 'ArrowRight' ? 1 : event.key === 'ArrowUp' || event.key === 'ArrowLeft' ? -1 : 0;
      if (step) {
        event.preventDefault();
        const next = blocks[Math.min(blocks.length - 1, Math.max(0, at + step))];
        if (next) openBlock(next);
      } else if (event.key === 'Enter' && document.activeElement && document.activeElement.dataset.block) {
        event.preventDefault();
        openBlock(blocks[index.get(document.activeElement.dataset.block)]);
      } else if ((event.key === 'Escape' || event.key === 'Home') && open) {
        event.preventDefault();
        if (shelf) { shelfOpen = null; paintReader(); } else go(model.head.address);
      }
    });

    const refers = h('button', {
      class: 'mbk-switch lens-toggle', 'aria-pressed': String(refersOn),
      title: 'Show the plain references between blocks',
      onclick: () => {
        refersOn = !refersOn;
        try { localStorage.setItem('zt-refers-edges', refersOn ? 'on' : 'off'); } catch { /* the switch still works this session */ }
        paintReader();
      },
    }, 'Refers');

    // ---- the open block close up: the chapter card, its cards tucked under it ----
    let close = null;
    if (open) {
      // An empirical model's results are its estimates (docs/mockups/empirical-board.html).
      const isResult = (c) => Boolean(c.facet && /^结果/.test(c.facet)) || Boolean(c.badge && c.badge.kind === 'estimate');
      // A Card's own page flags in the close-up: the blocks its Links reach (left) and the blocks
      // whose Links reach it (right); pointing lifts those blocks' cards on the board.
      const cardFlags = (addresses) => {
        const sides = { left: new Map(), right: new Map() };
        for (const at of addresses) for (const p of layout.ports[at] || []) {
          const side = p.dir === 'out' ? 'left' : 'right';
          sides[side].set(p.block, (sides[side].get(p.block) || 0) + p.count);
        }
        return ['left', 'right'].map((side) => {
          const list = [...sides[side].entries()].sort((a, b) => index.get(a[0]) - index.get(b[0]));
          if (!list.length) return null;
          return h('span', { class: `mbn-flags ${side}` }, list.slice(0, FLAGS + 2).map(([block, count]) => {
            const el = h('button', {
              class: 'mbn-flag',
              title: `${count} Link${count === 1 ? '' : 's'} ${side === 'left' ? 'to' : 'from'} ${nameOf(block)}`,
              onclick: (event) => { event.stopPropagation(); go(blocks[index.get(block)].head); },
            }, titleNodes(shortName(block)));
            el.addEventListener('mouseenter', () => lift(new Set([open.id, block])));
            el.addEventListener('mouseleave', unlift);
            return el;
          }));
        });
      };
      // The proof under a pulled-out result: its proof steps plus any sibling descendants (边界/例示, M3).
      const proofOf = (c) => {
        const proofAddrs = (c.proof && c.proof.addresses) || [];
        const extras = (c.descendants || []).filter((at) => !proofAddrs.includes(at));
        if (!proofAddrs.length && !extras.length) return null;
        const inKids = proofAddrs.includes(here) || extras.includes(here);
        if (!inKids && c.address !== here) return null;
        const n = proofAddrs.length;
        const items = proofAddrs.map((at, i) => {
          const part = partOf.get(at);
          return h('li', { class: 'mbn-slip' + (at === here ? ' here' : ''), style: `z-index: ${i + 1}` },
            h('button', { onclick: (event) => { event.stopPropagation(); go(at); }, title: at },
              h('span', { class: 'mbk-step', text: `${i + 1}/${n}` }),
              h('span', { class: 'mbk-step-title' }, titleNodes(part ? bareTitle(part.title) : at))));
        });
        for (const at of extras) {
          const part = partOf.get(at);
          items.push(h('li', { class: 'mbn-slip aside' + (at === here ? ' here' : ''), style: `z-index: ${items.length + 1}` },
            h('button', { onclick: (event) => { event.stopPropagation(); go(at); }, title: at },
              h('span', { class: 'mbk-step' }, titleNodes(part && part.facet ? splitFacetColon(facetLabel(part.facet))[0].trim() : '附')),
              h('span', { class: 'mbk-step-title' }, titleNodes(part ? bareTitle(part.title) : at)))));
        }
        return h('ol', { class: 'mbn-proof', 'aria-label': 'Proof chain' }, items);
      };
      // A borrowed card (共用) names the model it lives in; the stamp opens that model.
      const homeOf = new Map(((model.build && model.build.order) || []).filter((e) => e.line === 'shared' && e.home).map((e) => [e.address, e.home]));
      // The model a borrowed card lives in, by its title where a part names it.
      const homeTitle = (home) => {
        for (const p of model.parts) for (const m of p.also || []) if (m.address === home) return m.title;
        return null;
      };
      const homeButton = (home, label) => {
        const title = homeTitle(home);
        return h('button', {
          class: 'mbn-home', title: `Lives in the model ${home}${title ? ' — ' + title : ''}; this model borrows it`,
          onclick: (event) => { event.stopPropagation(); go(home); },
        }, `⧉ ${label || (title ? bareTitle(title).split(/[：:]/)[0] : home)}`);
      };
      // In the close-up, the Card another model imports (a block root) carries the same flag.
      const lentAt = (at) => (model.lent || []).filter((l) => l.roots.includes(at));
      const lentStamp = (at) => {
        const list = lentAt(at);
        if (!list.length) return null;
        const flag = h('button', {
          class: 'mbn-lent inline', text: `⧉ ${list.length}`, title: `引入 by ${list.map((l) => l.model).join(', ')}`,
          onclick: (event) => { event.stopPropagation(); const r = offsetIn(flag, board); showBorrowers(list, { x: r.left, y: r.top + r.height }); },
        });
        flag.addEventListener('mouseenter', () => { const r = offsetIn(flag, board); showBorrowers(list, { x: r.left, y: r.top + r.height }); });
        flag.addEventListener('mouseleave', hidePairs);
        return flag;
      };
      const homeStamp = (c) => {
        const home = homeOf.get(c.address);
        // One import's shelf names its home once, in its header.
        if (!home || open.import) return null;
        return homeButton(home);
      };
      // A result's stack label reflects its declared justification kind (never overstating heuristic/numerical as 证明, M3).
      const proved = (c) => Boolean(c.facet && /^结果/.test(c.facet));
      const stackLabel = (c) => {
        if (!c.proof) return null;
        if (!proved(c)) return `▤ 下面 ${c.proof.steps} 张`;
        const j = (c.badge && c.badge.justification) || '';
        const kind = j.startsWith('启发式') ? '启发式' : j.startsWith('构造') ? '构造' : j.startsWith('图示') ? '图示' : j.startsWith('数值') ? '数值' : '证明';
        return `▤ ${kind} ${c.proof.steps} 步`;
      };
      const badgeOf = (c) => empiricalBadge(c.badge);
      // The ladder: the baseline is the chapter card; a rung per variant, a variant of a variant on
      // its own rung under it (its chain), the column it gives at the right.
      const ladderOf = (b) => {
        const rung = (at, badge, title) => h('div', {
          class: 'mbn-rung' + (at === here ? ' here' : ''), role: 'button', tabindex: '0', title: at,
          onclick: (event) => { event.stopPropagation(); go(at); },
          onkeydown: (event) => { if (event.key === 'Enter') go(at); },
        },
          h('span', { class: 'mbn-rung-text' }, titleNodes(badge && badge.change ? badge.change : bareTitle(title || at))),
          badge && badge.column ? h('span', { class: 'mbn-rung-col', text: badge.column }) : null);
        const nest = (c) => {
          const chain = (c.proof && c.proof.addresses) || [];
          // The chain below a rung, by depth: a direct child of the rung, then its own children.
          const kids = chain.filter((at) => at.split('|').length === c.address.split('|').length + 1);
          return h('li', {}, rung(c.address, c.badge, c.title),
            kids.length ? h('ul', { class: 'mbn-ladder' }, kids.map((at) => {
              const p = partOf.get(at) || {};
              const sub = { address: at, title: p.title, badge: (c.chain_badges || {})[at], chain_badges: c.chain_badges, proof: { addresses: chain.filter((x) => x.startsWith(at + '|')) } };
              return nest(sub);
            })) : null);
        };
        return h('ul', { class: 'mbn-ladder top', 'aria-label': 'The specification ladder' }, b.children.map(nest));
      };
      const tuck = (c, i) => {
        const kids = allKidsOf(c);
        const pulled = c.address === here || kids.includes(here);
        const el = h('div', {
          class: 'mbn-tuck' + (pulled ? ' pulled' : '') + (c.address === here ? ' here' : '') + (isResult(c) ? ' result' : ' aside'),
          style: `z-index: ${i + 2}; --tilt: ${ZtLayout.tilt(c.address)}deg`,
          role: 'button', tabindex: '0', title: c.address,
          onclick: () => go(c.address),
          onkeydown: (event) => { if (event.key === 'Enter') go(c.address); },
        },
          h('div', { class: 'mbn-tuck-head' },
            h('span', { class: 'mbk-facet' }, titleNodes(headLabel(c.facet))),
            pulled ? null : h('span', { class: 'mbn-tuck-line' }, titleNodes(bareTitle(c.title))),
            badgeOf(c),
            lentStamp(c.address),
            c.premise ? h('span', { class: 'mbn-premise', text: '前提', title: 'A premise in the home model that the imported block rests on: it comes in with the import' }) : null,
            homeStamp(c),
            c.proof ? h('button', {
              class: 'mbk-stack', title: 'Open this proof: its first step',
              onclick: (event) => { event.stopPropagation(); go(c.proof.first); },
            }, stackLabel(c)) : null),
          pulled ? [
            h('div', { class: 'mbk-title' }, titleNodes(bareTitle(c.title))),
            cardFlags([c.address, ...kids]),
            proofOf(c),
          ] : null);
        return el;
      };
      // A shelf (共用, 旁注) has no chapter card of its own: its header names what lies on it.
      const SHELF = {
        shared: '借来的构件：每张仍在它自己的模型里，本模型只引用它；右边的旗标是用到它的章。',
        aside: '旁注：直接挂在模型卡下、不属于任何一章的卡。',
      };
      // An import's shelf: its root, how it came in, and its home model (#210).
      const IMPORT_MODE = { block: '整块', card: '单卡', model: '整个模型' };
      const premises = open.children.filter((c) => c.premise).length;
      const chapterEl = PLAIN[open.kind]
        ? h('div', { class: 'mbn-chapter shelf', style: `z-index: ${open.children.length + 3}` },
          h('div', { class: 'mbk-head' },
            h('span', { class: 'mbk-tab', text: open.title }),
            h('span', { class: 'mbk-count', text: `${open.members} 张` })),
          open.import
            ? h('p', { class: 'mbk-lead' },
              `${IMPORT_MODE[open.mode] || open.mode}引入${premises ? `，连同它在家模型里依赖的 ${premises} 张前提` : ''}；每张仍在家模型里。家：`,
              open.import ? homeButton(open.home, null) : null)
            : h('p', { class: 'mbk-lead', text: SHELF[open.kind] }))
        : h('div', { class: 'mbn-chapter' + (open.head === here ? ' here' : ''), style: `z-index: ${open.children.length + 3}` },
          h('div', { class: 'mbk-head' },
            h('span', { class: 'mbk-tab' }, titleNodes(headLabel(open.facet))),
            open.members > 1 ? h('span', { class: 'mbk-count', text: `${open.members} 张` }) : null,
            lentStamp(open.head)),
          h('button', { class: 'mbk-chapter', onclick: () => go(open.head), title: open.head }, titleNodes(bareTitle(open.title))),
          open.lead ? h('p', { class: 'mbk-lead' }, titleNodes(open.lead)) : null,
          cardFlags([open.head]));
      // A 规格 block opens as its ladder: each variant a rung that says what it changes.
      const ladder = /^规格/.test(open.facet || '') && open.children.some((c) => c.badge && c.badge.kind === 'specification');
      close = h('div', { class: 'mbn-close' }, chapterEl, ladder ? ladderOf(open) : h('div', { class: 'mbn-cascade' }, open.children.map(tuck)));
    }

    const expand = h('button', { class: 'mbn-expand', type: 'button', title: 'Lift the board to full screen (Esc puts it back)', 'aria-pressed': 'false' }, '⤢');
    board = h('div', { class: 'model-board blocks network' + (onHead ? ' on-head' : '') + (open ? ' has-focus' : ''), tabindex: '-1' }, expand, strip, scroller, close, pairsCard);
    const boardEl = board;
    const liftBoard = (on) => {
      boardEl.classList.toggle('expanded', on);
      expand.setAttribute('aria-pressed', on ? 'true' : 'false');
      expand.textContent = on ? '✕' : '⤢';
      expand.title = on ? 'Put the board back (Esc)' : 'Lift the board to full screen (Esc puts it back)';
      if (on) {
        document.addEventListener('keydown', onLiftKey, true);
        document.addEventListener('pointerdown', onLiftOutside, true);
        boardEl.focus({ preventScroll: true });
      } else {
        document.removeEventListener('keydown', onLiftKey, true);
        document.removeEventListener('pointerdown', onLiftOutside, true);
      }
    };
    const onLiftKey = (event) => {
      if (!document.body.contains(boardEl)) { liftBoard(false); return; }
      if (event.key === 'Escape') { event.preventDefault(); event.stopPropagation(); liftBoard(false); }
    };
    const onLiftOutside = (event) => {
      if (!document.body.contains(boardEl)) { liftBoard(false); return; }
      if (!boardEl.contains(event.target)) liftBoard(false);
    };
    expand.addEventListener('click', (event) => { event.stopPropagation(); liftBoard(!boardEl.classList.contains('expanded')); });

    // Place the cards: the tree laid out top to bottom, scaled to the board's width. A board taller
    // than TALL times its width shrinks its plain stations to tabs (ZtLayout.demotionOrder: stops
    // along a line first, interchanges and termini last; never the open block, its supporting cards
    // or the setting), and a run of tabs along one line lies in a row (ZtLayout.foldedTreeLayout).
    let place = null;
    const keep = new Set(blocks.filter((b) => b.kind === 'setting' || (level.get(b.id) && level.get(b.id) !== 'near' && level.get(b.id) !== 'far')).map((b) => b.id));
    const demotable = ZtLayout.demotionOrder(blocks, tree, edges.filter((e) => refersOn || e.kind !== 'refers'), keep);
    const layoutTree = () => {
      const avail = Math.max(200, scroller.clientWidth);
      const lay = (small) => ZtLayout.foldedTreeLayout(tree.roots, tree.children, (id) => (small.has(id) ? NET.far : sizeOf(id)), {
        gapX: 34, gapY: 30, runGap: 10, maxRun: Math.max(2, Math.floor((avail - 20) / (NET.far.w + 10))),
        small: (id) => small.has(id) || sizeOf(id) === NET.far,
      });
      const small = new Set();
      let out = lay(small);
      const tall = (l) => l.height * Math.min(1, avail / Math.max(1, l.width)) > Math.max(420, avail * TALL);
      for (const id of demotable) {
        if (!tall(out)) break;
        if (sizeOf(id) === NET.far) continue;
        small.add(id);
        out = lay(small);
      }
      shrunk = small;
      const scale = Math.max(Math.min(1, MIN_BOARD_SCALE), Math.min(1, avail / Math.max(1, out.width)));
      return { at: out.pos, width: out.width, height: out.height, scale, offset: Math.max(0, (avail - out.width * scale) / 2), avail };
    };
    let shrunk = new Set();
    // The transit map: the tree's lines and the forward faults always, the open (or pointed) block's
    // own lines inked. A line leaves its premise's card from the lower edge and ends at the station
    // of the card that rests on it; within one layer it runs through the gap below the cards; one
    // that skips layers takes a free corridor; a forward fault leaves its premise's station upward.
    const treeEdges = new Set();
    for (const b of blocks) {
      const parent = tree.parent[b.id];
      if (!parent) continue;
      const best = edges.filter((e) => e.kind === 'rests-on' && e.from_block === b.id && e.to_block === parent).sort((x, y) => y.count - x.count)[0];
      if (best) treeEdges.add(best);
    }
    const faults = edges.filter(isUp);
    let drawnFor = null;
    const draw = (hover = null) => {
      if (!place) return;
      drawnFor = hover;
      const lens = hover == null ? layout : layoutFor(hover);
      for (const svgEl of [lines, stations]) {
        svgEl.setAttribute('width', place.width);
        svgEl.setAttribute('height', place.height);
        svgEl.setAttribute('viewBox', `0 0 ${place.width} ${place.height}`);
        svgEl.replaceChildren();
      }
      const key = (e) => `${e.from_block}>${e.to_block}>${e.kind}`;
      const hot = new Set(lens.ribbons.filter((x) => x.hot).map(key));
      const list = new Map();
      for (const x of lens.ribbons) list.set(key(x), x);
      for (const e of treeEdges) list.set(key(e), { ...(list.get(key(e)) || e), tree: true });
      for (const e of faults) if (!list.has(key(e))) list.set(key(e), { ...e, up: true });
      const boxes = Object.values(place.at);
      const lanes = new Map();
      const ordered = [...list.values()].filter((x) => place.at[x.from_block] && place.at[x.to_block])
        .sort((a, b) => Number(hot.has(key(a))) - Number(hot.has(key(b))) || Number(Boolean(a.up)) - Number(Boolean(b.up)));
      // The lines that leave one premise downward past other cards share one corridor (a trunk with
      // branches); the shift that keeps it off another line's corridor is the same for the whole trunk.
      const trunk = ZtLayout.trunks(ordered.map((x) => ({ key: key(x), premise: place.at[x.to_block], dependent: place.at[x.from_block] })), boxes);
      const trunkShift = new Map();
      for (const x of ordered) {
        const premise = place.at[x.to_block];
        const dependent = place.at[x.from_block];
        const station = (q) => ({ x: q.cx, y: q.y });
        const foot = (q) => ({ x: q.cx, y: q.y + q.h });
        let d;
        let mid;
        if (premise.run && premise.run === dependent.run && Math.abs(premise.ri - dependent.ri) === 1) {
          // Two stops next to each other on a line folded into a row: one straight leg between their stations.
          d = `M ${premise.cx} ${premise.y} H ${dependent.cx}`;
          mid = { x: (premise.cx + dependent.cx) / 2, y: premise.y };
        } else if (premise.depth === dependent.depth) {
          const below = Math.max(premise.y + premise.h, dependent.y + dependent.h) + 15;
          const pts = [[premise.cx, premise.y + premise.h], [premise.cx, below], [dependent.cx, below], [dependent.cx, dependent.y + dependent.h]];
          d = ZtLayout.roundedPath(pts, 9);
          mid = { x: (premise.cx + dependent.cx) / 2, y: below };
        } else {
          const down = premise.y < dependent.y;
          const p1 = down ? foot(premise) : station(premise);
          const p2 = down ? station(dependent) : foot(dependent);
          const between = boxes.filter((q) => q.depth > Math.min(premise.depth, dependent.depth) && q.depth < Math.max(premise.depth, dependent.depth));
          const lane = trunk.get(key(x));
          let route = ZtLayout.threadPath(p1, p2, between, { half: 15, lane });
          if (route.lane != null) {
            const k = Math.round(route.lane);
            let n = lane != null ? trunkShift.get(x.to_block) : undefined;
            if (n === undefined) {
              n = lanes.get(k) || 0;
              lanes.set(k, n + 1);
              if (lane != null) trunkShift.set(x.to_block, n);
            }
            if (n) route = ZtLayout.threadPath(p1, p2, between, { half: 15 - Math.min(n, 3) * 3, shift: (n % 2 ? 1 : -1) * Math.ceil(n / 2) * 6, lane });
            d = ZtLayout.roundedPath(route.points, 9);
          } else {
            d = route.d;
          }
          mid = route.mid;
        }
        const kind = KINDS[x.kind] ? x.kind : 'refers';
        const isHot = hot.has(key(x));
        const group = svg('g', { class: `mbk-ribbon kind-${kind}` + (isHot ? ' hot' : '') + (x.up ? ' up' : '') + (x.tree ? ' tree' : '') });
        const hit = svg('path', { d, class: 'hit' });
        const flag = { edges: [x], count: x.count, up: Boolean(x.up) };
        hit.addEventListener('mouseenter', () => {
          const box = offsetIn(scroller, board);
          showPairs(flag, x.from_block, x.to_block, { x: box.left - scroller.scrollLeft + place.offset + mid.x * place.scale, y: box.top + mid.y * place.scale });
        });
        hit.addEventListener('mouseleave', hidePairs);
        hit.addEventListener('click', () => openBridge(flag));
        group.append(svg('path', { d, class: 'line' }), hit);
        lines.append(group);
      }
      // A station on each card's upper edge: the open block's in the pointer's colour, an
      // unanchored block's in the fault colour.
      for (const [id, q] of Object.entries(place.at)) {
        const state = open && id === open.id ? ' here' : unanchored.has(id) ? ' fault' : '';
        stations.append(svg('circle', { cx: q.cx, cy: q.y, r: q.h < 40 ? 4.5 : 6, class: 'station' + state }));
      }
      board.classList.toggle('pointing-line', hover != null);
    };

    // Object permanence: a card that moved since the last board slides from where it stood.
    const settle = () => {
      place = layoutTree();
      layer.style.width = `${place.width}px`;
      layer.style.height = `${place.height}px`;
      layer.style.transform = `translateX(${place.offset}px) scale(${place.scale})`;
      net.style.height = `${Math.ceil(place.height * place.scale) + 8}px`;
      net.style.width = `${Math.max(place.avail, Math.ceil(place.width * place.scale + place.offset))}px`;
      scroller.classList.toggle('wide', place.width * place.scale > place.avail + 1);
      for (const [id, node] of nodes) {
        const p = place.at[id];
        if (!p) { node.hidden = true; continue; }
        if (node.zt.full) {
          const small = shrunk.has(id);
          node.classList.toggle(`level-${node.zt.level}`, !small);
          node.classList.toggle('level-far', small);
          node.classList.toggle('shrunk', small);
          node.replaceChildren(...(small ? node.zt.tab : node.zt.full).filter(Boolean));
          styleBlockTile(node);
        }
        node.style.left = `${p.x}px`;
        node.style.top = `${p.y}px`;
        node.style.width = `${p.w}px`;
        node.style.height = `${p.h}px`;
        const key = model.head.address + ' ' + id;
        const before = blockRects.get(key);
        if (before && node.animate && (Math.abs(before.x - p.x) > 1 || Math.abs(before.y - p.y) > 1)) {
          node.animate([
            { transform: `translate(${before.x - p.x}px, ${before.y - p.y}px)` },
            { transform: 'translate(0, 0)' },
          ], { duration: 300, easing: 'ease-in-out' });
        }
        blockRects.set(key, { x: p.x, y: p.y });
      }
      draw(drawnFor);
    };

    const tags = (model.build && model.build.family_tags) || [];
    const summary = [
      `Model · ${blocks.filter((b) => !PLAIN[b.kind]).length} blocks`,
      `${model.parts.length} parts`,
      `${edges.filter((e) => refersOn || e.kind !== 'refers').reduce((n, e) => n + e.count, 0)} Links between blocks`,
      ...(tags.length ? [tags.join(' · ')] : []),
    ].join(' · ');
    const label = h('div', { class: 'section-label mbk-label' }, h('span', { text: summary, title: 'A line runs from a block to each block that rests on it; point at a line for its Card pairs' }), refers);

    if (bridgeEdge) {
      return [label, bridgeView(model, bridgeEdge, { nameOf, headLabel, partOf, here, index, blocks, up: isUp(bridgeEdge) }), buildFaults(model)];
    }
    let lastWidth;
    const scheduleSettle = onNextFrame(() => {
      const width = scroller.clientWidth;
      if (width === lastWidth) return;
      lastWidth = width;
      settle();
    });
    setTimeout(scheduleSettle);
    new ResizeObserver(scheduleSettle).observe(scroller);
    return [label, board, buildFaults(model)];
  }

  /**
   * The two-block view of one pair of blocks (#201, P3): each Link between them laid out as two
   * cards side by side in one row, the premise on the left and the Card that rests on it on the
   * right, no line between them. Esc or the close button puts the blocks back on the board.
   */
  function bridgeView(model, edge, ctx) {
    const { left, right, threads } = ZtLayout.bridgeLayout(edge);
    const kind = KINDS[edge.kind] ? edge.kind : 'refers';
    const close = () => {
      bridgeOpen = null;
      document.removeEventListener('keydown', onKey, true);
      paintReader();
    };
    const onKey = (event) => {
      if (event.key === 'Escape' && document.body.contains(view)) { event.preventDefault(); event.stopPropagation(); close(); }
      else if (!document.body.contains(view)) document.removeEventListener('keydown', onKey, true);
    };
    document.addEventListener('keydown', onKey, true);
    const cardEl = (at) => {
      const p = ctx.partOf.get(at);
      return h('button', { class: 'mbk-bcard' + (at === ctx.here ? ' here' : ''), title: at, style: `--tilt: ${ZtLayout.tilt(at)}deg`, onclick: () => go(at) },
        h('span', { class: 'mbk-facet' }, titleNodes(p ? ctx.headLabel(p.facet) : at)),
        h('span', { class: 'mbk-title' }, titleNodes(p ? bareTitle(p.title) : at)));
    };
    const head = (id) => {
      const b = ctx.blocks[ctx.index.get(id)];
      return h('div', { class: 'mbk-bcol-head' },
        h('span', { class: 'mbk-tab' }, titleNodes(ctx.headLabel(b.facet) || ctx.nameOf(id))),
        h('button', { class: 'mbk-bcol-title', onclick: () => go(b.head), title: b.head }, titleNodes(bareTitle(b.title))));
    };
    const view = h('div', { class: 'mbk-bridge' + (ctx.up ? ' up' : '') },
      h('div', { class: 'mbk-bridge-bar' },
        h('button', { class: 'mbk-bridge-close', onclick: close, title: 'Back to the board (Esc)' }, '← Board'),
        h('span', {}, h('b', {}, titleNodes(ctx.nameOf(edge.from_block))), ` ${KINDS[kind].fwd} `, h('b', {}, titleNodes(ctx.nameOf(edge.to_block))), ` · ${edge.count} Link${edge.count === 1 ? '' : 's'}`)),
      ctx.up ? h('p', { class: 'mbk-pairs-fault', text: 'Forward: the right block rests on a later block. File the premise before it, or move the Card that rests on it after the premise.' }) : null,
      h('div', { class: 'mbk-bridge-body' },
        head(edge.to_block), head(edge.from_block),
        threads.map(([li, ri]) => [cardEl(left[li]), cardEl(right[ri])])));
    return view;
  }

  /**
   * What keeps a reader from building the model from its own Cards, from `build`: premises
   * outside the model, steps that rest on later steps, and steps with no path back to the
   * setting. Each fault names its fix and opens the Card it starts from. Tolerated premises of
   * shared parts are counted, not listed: they stay in their home model.
   */
  function buildFaults(model) {
    const build = model.build;
    if (!build) return null;
    const rows = [
      ...(build.closure || []).map((f) => ({ at: f.from, kind: 'outside', text: f.fix })),
      ...(build.forward || []).map((f) => ({ at: f.from, kind: 'forward', text: f.fix })),
      ...(build.unanchored || []).map((f) => ({ at: f.address, kind: 'unanchored', text: f.fix })),
      // A part (分部) that starts off the main line (#204).
      ...(build.parts || []).map((f) => ({ at: model.head.address, kind: 'part', text: f.fix })),
      // Imports (#205): a line that names no part of another model, a block that rests on this model.
      ...(build.import_target || []).map((f) => ({ at: model.head.address, kind: 'import', text: f.fix })),
      ...(build.import_cycle || []).map((f) => ({ at: f.from, kind: 'cycle', text: f.fix })),
    ];
    // Level 2 formal Layer 1 role/structure faults, shown separately from self-sufficiency (M3).
    const formalRows = [
      ...(build.formal_shape || []).map((f) => ({ at: f.address || model.head.address, kind: 'shape', text: f.fix })),
      ...(build.setting_dependency || []).map((f) => ({ at: f.address || model.head.address, kind: 'setting', text: f.fix })),
      ...(build.criterion_unbound || []).map((f) => ({ at: f.address || model.head.address, kind: 'criterion', text: f.fix })),
      ...(build.result_unbound || []).map((f) => ({ at: f.address || model.head.address, kind: 'result', text: f.fix })),
      ...(build.proof_unbound || []).map((f) => ({ at: f.address || model.head.address, kind: 'proof', text: f.fix })),
      ...(build.experiment_unbound || []).map((f) => ({ at: f.address || model.head.address, kind: 'experiment', text: f.fix })),
      ...(build.symbol_uncovered || []).map((f) => ({ at: f.address || model.head.address, kind: 'symbol', text: f.fix })),
    ];
    // A Link from the Model Card that shares a part by accident: advice, not a fault.
    const stray = (build.false_share || []).map((f) => ({ at: model.head.address, kind: 'false share', text: f.fix }));
    const tolerated = (build.tolerated || []).length;
    if (!rows.length && !formalRows.length && !stray.length) {
      return h('div', { class: 'mb-build ok', title: 'Every premise is a member, and every step rests on earlier steps' },
        `Self-sufficient${tolerated ? ` · ${tolerated} premise${tolerated === 1 ? '' : 's'} kept in a shared part’s home model` : ''}`);
    }
    return h('details', { class: 'mb-build' },
      h('summary', { text: `Build · ${rows.length} fault${rows.length === 1 ? '' : 's'}${formalRows.length ? ` · ${formalRows.length} formal` : ''}${stray.length ? ` · ${stray.length} false share${stray.length === 1 ? '' : 's'}` : ''}${tolerated ? ` · ${tolerated} tolerated` : ''}` }),
      [...rows, ...formalRows, ...stray].map((row) => h('button', { class: 'mb-reason fault ' + row.kind, onclick: () => go(row.at), title: row.at },
        h('span', { class: 'mb-kind', text: row.kind }),
        h('span', { class: 'note' }, titleNodes(row.text)))));
  }

  // ------------------------------------------------------------- math units
  // A Model Card with a Math form states one unit of a theory, or a whole theory (src/math.rs).
  // The reader meets a unit in one of three reading modes: Learn (first study, one station at
  // a time), Review (the focus cards lie face down: recall, then turn over), and Look up (the
  // statement and its labels, as a tool for another proof). get_model's `math` holds the study
  // order and the theory's dependency order; these views only lay them out.
  const READING = {
    learn: { label: 'Learn', key: '1', note: 'first study: one station at a time; proof steps lie face down until you turn them' },
    review: { label: 'Review', key: '2', note: 'recall: the focus cards lie face down; recall each one, then turn it over' },
    lookup: { label: 'Look up', key: '3', note: 'use the unit as a tool: its statement and labels only' },
  };
  const PASSES = { meet: 'Meet', why: 'Why', boundary: 'Boundary', connect: 'Connect', recall: 'Recall', 'look up': 'Look up' };
  state.reading = READING[store.get('zt-reading')] ? store.get('zt-reading') : 'learn';
  const setReading = (mode) => { state.reading = mode; store.set('zt-reading', mode); };
  const isUnit = (model) => Boolean(model && model.head && model.math && model.form && model.form !== 'theory');
  const isTheory = (model) => Boolean(model && model.head && model.math && model.form === 'theory');
  /** A unit or a Theory Card: what the study desk opens on. */
  const isStudied = (card) => Boolean(card && (isUnit(card.model) || (isTheory(card.model) && card.model.head.address === card.address)));

  const MAX_CARD_CACHE = 24;
  const cardCache = { revision: null, cards: new Map() };
  const cardRevision = () => state.contentRevision ?? overviewContentRevision(state.overview) ?? state.revision;
  const cardReadKey = (revision, address, via, places) => JSON.stringify([revision, address, via || '', places]);
  const cardReadPath = (address, via) => 'card?at=' + enc(address) + (via ? '&via=' + enc(via) : '');

  function clearCardCache(revision = cardRevision()) {
    // Replacing the map also prevents an earlier navigation read from filling it after a write.
    Object.assign(cardCache, { revision, cards: new Map() });
  }

  function currentCardCache(revision) {
    if (cardCache.revision !== revision) clearCardCache(revision);
    return cardCache.cards;
  }

  function evictCardRead(address, via, revision) {
    const { cards } = cardCache;
    cards.delete(cardReadKey(revision, address, via, false));
    cards.delete(cardReadKey(revision, address, via, true));
  }

  async function readCardWithPlaces(address, via, revision, signal, { fresh = false } = {}) {
    const generation = archiveReadGeneration;
    const cards = revision === cardRevision() ? currentCardCache(revision) : null;
    if (fresh) evictCardRead(address, via, revision);
    const key = cardReadKey(revision, address, via, true);
    const cached = cards && lruGet(cards, key);
    if (cached) return cached;
    // Keep the transport private to this navigation until it completes. A superseded move can
    // abort its request without aborting a reader on the study desk or the board.
    const pending = api(cardReadPath(address, via) + '&places=1', undefined, signal);
    const card = await pending;
    if (cards && generation === archiveReadGeneration && !signal?.aborted && revision === cardRevision() && cards === cardCache.cards
      && sameContentRevision(card, revision)) {
      rememberCardAppearance(card);
      if (!cards.has(key)) lruSet(cards, key, pending, MAX_CARD_CACHE);
    }
    return card;
  }

  function cardAt(address, { via } = {}) {
    const generation = archiveReadGeneration;
    const revision = cardRevision();
    const cards = currentCardCache(revision);
    const key = cardReadKey(revision, address, via, false);
    const cached = lruGet(cards, cardReadKey(revision, address, via, true)) ?? lruGet(cards, key);
    if (cached) return cached;
    const pending = api(cardReadPath(address, via)).then((card) => {
      requireCoherent(generation === archiveReadGeneration && sameContentRevision(card, revision)
        && cardRevision() === revision && cards === cardCache.cards);
      rememberCardAppearance(card);
      return card;
    });
    pending.catch(discard);
    return lruSet(cards, key, pending, MAX_CARD_CACHE);

    function discard() {
      if (cardCache.cards.get(key) === pending) cardCache.cards.delete(key);
    }
  }
  /** The labels (H1, C2, ...) a Card names, in its facet, title, or body. */
  const labelsOf = (card) => ZtLayout.labelsIn(`${card.facet || ''} ${card.title || ''} ${card.body || ''}`);
  /**
   * The labels each Card of a unit uses: the ones it names, and the ones of a hypothesis role
   * (`假设作用：H2`) that links it, so a counterexample lifts with the hypothesis it shows.
   * Returns address -> labels joined by spaces.
   */
  function unitLabels(cards) {
    const labels = new Map(cards.map((card) => [card.address, labelsOf(card)]));
    for (const card of cards) {
      if (!/^(假设作用|hypothesis role)/i.test(card.facet || '')) continue;
      for (const link of card.outbound || []) {
        const target = labels.get(link.address);
        if (target) for (const label of labels.get(card.address)) target.add(label);
      }
    }
    return new Map([...labels].map(([address, set]) => [address, [...set].join(' ')]));
  }

  // A unit's Model Card opens its sections with bold labels: `**动机**：`, `**陈述**：`.
  const STATEMENT = ['陈述', '定义', '公理', 'statement', 'definition', 'axiom'];
  const MOTIVE = ['动机', 'motive', 'motivation'];
  const NOT_STATEMENT = [...MOTIVE, '思路', '结构', '来源', 'idea', 'structure', 'source'];
  /** The top-level blocks of a rendered body, grouped by the bold label that opens a section. */
  function sectionsOf(md) {
    const sections = [{ name: '', blocks: [] }];
    for (const block of md.children) {
      const lead = block.firstElementChild;
      const after = lead && block.firstChild === lead && lead.tagName === 'STRONG'
        ? block.textContent.slice(lead.textContent.length).trimStart() : '';
      if (/^[：:]/.test(after)) sections.push({ name: lead.textContent.trim().toLowerCase(), blocks: [] });
      sections[sections.length - 1].blocks.push(block);
    }
    return sections;
  }
  /** Keep only a body's statement (`statement`) or its motive (`motive`); false when it has none. */
  function keepSections(md, which) {
    const sections = sectionsOf(md);
    let keep = sections.filter((section) => (which === 'motive' ? MOTIVE : STATEMENT).includes(section.name));
    if (!keep.length && which === 'statement') keep = sections.filter((section) => !NOT_STATEMENT.includes(section.name));
    const kept = new Set(keep.flatMap((section) => section.blocks));
    for (const block of [...md.children]) if (!kept.has(block)) block.remove();
    return kept.size > 0;
  }

  /** Turn each `(H1)` or `（C2）` of a rendered body into a label chip. */
  function chipLabels(root) {
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT, {
      acceptNode: (node) => (node.parentElement.closest('.math-inline, .math-display, .katex, code, pre, .lchip')
        ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT),
    });
    const found = [];
    while (walker.nextNode()) found.push(walker.currentNode);
    for (const node of found) {
      const parts = node.textContent.split(/[(（]([HC][0-9]+)[)）]/);
      if (parts.length < 2) continue;
      node.replaceWith(...parts.map((part, at) => (at % 2
        ? h('span', { class: 'lchip', tabindex: '0', dataset: { label: part }, title: `${part}: point at it to lift the Cards that use it`, text: part })
        : part)).filter((part) => part !== ''));
    }
  }

  /**
   * Label chips lift the Cards that use them: pointing at `H1` lifts, inside `scope`, every
   * element whose `data-labels` names H1 (a proof step that uses it, its counterexample). `ready`
   * may first fill in the labels (the Cards are read on the first point).
   */
  function wireLabels(listen, { scope = () => listen, ready, onLift } = {}) {
    // The Card that holds the chip the reader points at stays where it is.
    const lift = (container, from, on) => {
      const label = from.dataset.label;
      for (const chip of container.querySelectorAll(`.lchip[data-label="${label}"]`)) chip.classList.toggle('on', on);
      for (const node of container.querySelectorAll('[data-labels]')) {
        if (node.dataset.labels.split(' ').includes(label)) node.classList.toggle('lchip-lift', on && !node.contains(from));
      }
      onLift?.(label, on);
    };
    let pointed = null;
    let focused = null;
    let lit = null;
    const update = () => {
      const chip = pointed ?? focused;
      const container = scope();
      if (lit && (lit.chip !== chip || lit.container !== container)) {
        lift(lit.container, lit.chip, false);
        lit = null;
      }
      if (!chip || lit || !container.isConnected) return;
      const paint = () => {
        if (lit || (pointed ?? focused) !== chip || scope() !== container || !container.isConnected) return;
        lift(container, chip, true);
        lit = { chip, container };
      };
      const pending = ready?.();
      if (pending) pending.then(paint);
      else paint();
    };
    const track = (enter, leave, set) => {
      listen.addEventListener(enter, (event) => {
        const chip = event.target.closest?.('.lchip');
        if (!chip) return;
        set(chip);
        update();
      });
      listen.addEventListener(leave, (event) => {
        const chip = event.target.closest?.('.lchip');
        if (!chip || event.relatedTarget?.closest?.('.lchip') === chip) return;
        set(null);
        update();
      });
    };
    track('pointerover', 'pointerout', (chip) => { pointed = chip; });
    track('focusin', 'focusout', (chip) => { focused = chip; });
  }

  /** On a unit's Model Card in the reader: chips on its statement lift the model board's slips. */
  function wireUnitReader(root, card) {
    const model = card.model;
    if (!isUnit(model) || model.head.address !== card.address) return;
    chipLabels(root);
    const scope = () => root.closest('.card') || root;
    const partLabels = model.math?.part_labels;
    const entries = partLabels == null ? null : Object.entries(partLabels);
    const apply = (container, labels) => {
      const byAddress = new Map(labels);
      for (const slip of container.querySelectorAll('.mb-slip[data-at], .mbn-node[data-at]')) {
        const names = byAddress.get(slip.dataset.at);
        if (names) slip.dataset.labels = Array.isArray(names) ? names.join(' ') : names;
      }
    };
    let filled = null;
    const ready = () => {
      const container = scope();
      if (entries) { apply(container, entries); return; }
      filled ||= Promise.all(model.parts.map((part) => cardAt(part.address).catch(() => null)))
        .then((parts) => unitLabels(parts.filter(Boolean)));
      return filled.then((labels) => {
        if (container.isConnected && scope() === container) apply(container, labels);
      });
    };
    wireLabels(root, { scope, ready });
  }

  // ------------------------------------------------------------ tool tabs
  // A cited premise is a tab on the edge of the desk or the board. Opening it brings the unit
  // half out of the box in Look up mode: its statement and chips only. A tab held down drops
  // the unit back when let go; a tab clicked keeps it out until it is clicked again or Esc.
  const pullout = { node: null, address: null, held: 0, card: null, homeStation: null };
  function toolTab(tool, extra) {
    const tab = h('button', {
      class: 'ttab' + (tool.just_in_time ? ' new' : '') + (extra ? ' ' + extra : ''),
      title: `${tool.form || 'unit'} ${tool.address} — ${tool.title}\nPull it out of the box (hold to peek)`,
      dataset: { at: tool.address },
    },
      h('span', { class: 'ttab-form', text: tool.form || 'unit' }),
      h('span', { class: 'ttab-title' }, titleNodes(bareTitle(tool.title || tool.address))),
      tool.just_in_time ? h('span', { class: 'ttab-new', text: 'new' }) : null);
    tab.addEventListener('pointerdown', (event) => {
      if (event.button !== 0) return;
      pullout.held = performance.now();
      if (pullout.address === tool.address) { dropBack(); pullout.held = 0; return; }
      pullOut(tool.address, tab).catch(fail);
    });
    tab.addEventListener('pointerup', () => { if (pullout.held && performance.now() - pullout.held > 350) dropBack(); pullout.held = 0; });
    tab.addEventListener('keydown', (event) => {
      if (event.key !== 'Enter' && event.key !== ' ') return;
      event.preventDefault();
      event.stopPropagation();
      if (pullout.address === tool.address) dropBack(); else pullOut(tool.address, tab).catch(fail);
    });
    return tab;
  }

  /** Bring a unit (or any Card of a unit) half out of the box beside `from`: Look up mode. */
  async function pullOut(address, from) {
    dropBack(true);
    pullout.address = address;
    const card = await cardAt(address);
    if (pullout.address !== address) return;
    const unitHead = card.model && card.model.head && card.model.head.address === address && isUnit(card.model);
    const md = h('div', { class: 'md' });
    md.innerHTML = card.html;
    // A unit is a tool by its statement; any other Card shows its whole body.
    if (unitHead) keepSections(md, 'statement');
    if (unitHead) chipLabels(md);
    wireMarkdown(md, { card, cardId: null, coordId: null, fingerprint: null, canEdit: false, mode: PORTABLE ? 'portable' : 'preview' });
    const node = h('aside', { class: 'pullout', role: 'dialog', 'aria-label': `Look up ${address}` },
      h('div', { class: 'pullout-card' },
        h('header', { class: 'pullout-head' },
          unitHead ? typeStamp(card.type, null, null, null, card.level, card.form) : h('span', { class: 'sd-facet' }, titleNodes(facetLabel(card.facet) || card.type)),
          placeStamps(address, ({ list }) => {
            if (pullout.node !== node) return;
            const home = list.find((place) => place.home);
            if (home && !sameCardIdentity(pullout.card, home)) return;
            pullout.homeStation = home ? { ...home, archive_revision: home.archive_revision ?? state.revision } : null;
            applyCardAppearance($('.pullout-card', node), cardAppearance(pullout.card, { station: pullout.homeStation }));
          }),
          h('button', { class: 'open-btn', type: 'button', title: 'Open this Card in the reader', text: 'Open', onclick: () => { study.close(); dropBack(); go(address); } }),
          h('button', { class: 'pullout-close', title: 'Drop it back into the box (Esc)', 'aria-label': 'Drop back', text: '×', onclick: () => dropBack() })),
        h('h3', { class: 'pullout-title' }, titleNodes(card.title || address)),
        study.canEnter(card) ? h('button', {
          class: 'btn pullout-study', title: 'Study its proof here, then come back to the step',
          onclick: () => {
            const rect = node.querySelector('.pullout-card').getBoundingClientRect();
            dropBack(true);
            study.enter(address, rect).catch(fail);
          },
        }, 'Study its proof', h('span', { 'aria-hidden': 'true', text: '→' })) : null,
        md),
      h('div', { class: 'pullout-lip', 'aria-hidden': 'true' }));
    applyCardAppearance($('.pullout-card', node), cardAppearance(card));
    // It rises out of the box under the tab that holds it.
    const rect = from?.getBoundingClientRect();
    const width = Math.min(460, window.innerWidth - 32);
    const left = rect ? Math.max(16, Math.min(window.innerWidth - width - 16, rect.left + rect.width / 2 - width / 2)) : (window.innerWidth - width) / 2;
    node.style.setProperty('--pull-left', left + 'px');
    node.style.setProperty('--pull-width', width + 'px');
    document.body.append(node);
    wireLabels(node);
    pullout.node = node;
    pullout.card = card;
    for (const tab of document.querySelectorAll('.ttab')) tab.classList.toggle('out', tab.dataset.at === address);
    requestAnimationFrame(() => node.classList.add('up'));
  }

  const sameCardIdentity = (a, b) => !a?.card_id || !b?.card_id || a.card_id === b.card_id;

  function mergeCardSummary(card, address) {
    const summary = lookupNode(address);
    // The Overview root is a placeholder with no Card bindings.
    return summary && summary !== state.overviewRoots.get(address) && !staleAppearance(summary.archive_revision)
      && sameCardIdentity(card, summary)
      ? { ...card, ...summary } : card;
  }

  function refreshPullout() {
    const { node, address: addr, card, homeStation } = pullout;
    if (!node || !addr) return;
    const face = $('.pullout-card', node);
    const station = staleAppearance(homeStation?.archive_revision) ? undefined : homeStation ?? undefined;
    applyCardAppearance(face, cardAppearance(mergeCardSummary(card, addr), { station }));
    if (PORTABLE || !staleAppearance(card?.archive_revision)) return;

    const fingerprint = state.fingerprint;
    cardAt(addr).then((fresh) => {
      if (pullout.address !== addr || pullout.node !== node || !node.isConnected
        || fingerprint !== state.fingerprint || staleAppearance(fresh.archive_revision)) return;
      if (!sameCardIdentity(card, fresh)) return;
      pullout.card = fresh;
      applyCardAppearance(face, cardAppearance(fresh));
    }).catch(() => { /* the pull-out keeps its last available face */ });
  }

  function dropBack(now) {
    const node = pullout.node;
    pullout.node = null;
    pullout.address = null;
    pullout.card = null;
    pullout.homeStation = null;
    for (const tab of document.querySelectorAll('.ttab.out')) tab.classList.remove('out');
    if (!node) return;
    if (now) { node.remove(); return; }
    node.classList.remove('up');
    setTimeout(() => node.remove(), 320);
  }

  // ---------------------------------------------------------- theory board
  /**
   * A Theory Card's board: its units laid out by dependency (layout.js `theoryRows`), each a
   * card whose size is its weight: a focus unit (a main result, a theory object, a unit many
   * cite) is a full card, a support unit a smaller card, a lemma a slim slip on the thread
   * between the results it connects, a corollary hung under its theorem, an axiom on the
   * bottom row. Tools from other theories are tabs on the left edge; the theories that use it,
   * tabs on the right. Ink follows the degree of interest: the open unit is lifted, the units
   * it cites and the units that cite it stay inked, the main results and objects keep their
   * ink, and the rest recede to their form and title. Pointing at a unit opens it for a
   * moment. In Review mode the main results lie face down: recall each from its title.
   */
  function theoryBoard(theory, openUnit) {
    const math = theory.model.math;
    const units = math.order || [];
    const byAddress = new Map(units.map((unit) => [unit.address, unit]));
    const users = new Map(units.map((unit) => [unit.address, []]));
    for (const unit of units) for (const premise of unit.cites || []) users.get(premise)?.push(unit.address);
    const { rows, base, hung } = ZtLayout.theoryRows(units);
    const review = state.reading === 'review';
    const nodes = new Map();
    const keep = (unit) => unit.main || unit.object || unit.weight === 'focus';
    const ink = (unit, open) => {
      if (unit.address === open) return 'here';
      if (open && ((byAddress.get(open)?.cites || []).includes(unit.address) || users.get(open)?.includes(unit.address))) return 'near';
      return keep(unit) ? 'keep' : 'far';
    };
    const shape = (unit) => (unit.form === 'lemma' && unit.weight === 'detail' ? 'slim' : unit.weight === 'focus' ? 'full' : 'small');

    const unitNode = (address, hangs) => {
      const unit = byAddress.get(address);
      const down = review && unit.main;
      const lvl = LEVELS[unit.level];
      const node = h('button', {
        class: `tb-unit ${hangs ? 'small hung' : shape(unit)}${down ? ' down' : ''}`,
        dataset: { at: address },
        title: `${unit.form}${lvl ? ' · ' + lvl.label : ''} · ${address}${unit.main ? ' · main result' : unit.object ? ' · theory object' : ''}${unit.load ? ` · cited by ${unit.load}` : ''}\n${unit.title}${down ? '\nFace down: recall the statement, then click to turn it over' : ''}`,
      },
        h('span', { class: 'tb-head' },
          h('span', { class: 'tb-form', text: unit.form }),
          unit.main ? h('span', { class: 'tb-role', text: 'main' }) : unit.object ? h('span', { class: 'tb-role', text: 'object' }) : null,
          unit.load >= 2 ? h('span', { class: 'tb-load', title: `${unit.load} units and models cite it`, text: `用于 ${unit.load}` }) : null),
        h('span', { class: 'tb-title' }, titleNodes(bareTitle(unit.title))),
        down ? h('span', { class: 'tb-statement', hidden: true }) : null);
      node.addEventListener('click', () => {
        // Face down: the first click turns it over to show the statement; the next opens it.
        if (node.classList.contains('down')) {
          node.classList.remove('down');
          node.classList.add('turned');
          cardAt(address).then((card) => {
            const md = h('div', { class: 'md' });
            md.innerHTML = card.html;
            keepSections(md, 'statement');
            chipLabels(md);
            wireMarkdown(md, { card, cardId: null, coordId: null, fingerprint: null, canEdit: false, mode: PORTABLE ? 'portable' : 'preview' });
            const slot = node.querySelector('.tb-statement');
            slot.replaceChildren(md);
            slot.hidden = false;
          }).catch(fail);
          return;
        }
        go(address);
      });
      nodes.set(address, node);
      return node;
    };
    const cell = (address) => h('div', { class: 'tb-cell' }, unitNode(address),
      (hung.get(address) || []).map((corollary) => unitNode(corollary, true)));
    const threads = svg('svg', { class: 'tb-threads', 'aria-hidden': 'true' });
    const toolsEdge = (math.tools || []).length ? h('div', { class: 'tb-edge tools', 'aria-label': 'Tools from other theories' },
      h('span', { class: 'mb-tray', text: 'Tools' }),
      math.tools.map((tool) => toolTab(tool))) : null;
    const usersEdge = (math.users || []).filter((user) => user.theory).length ? h('div', { class: 'tb-edge users', 'aria-label': 'Theories that use this one' },
      h('span', { class: 'mb-tray', text: '后续' }),
      math.users.filter((user) => user.theory).map((user) => h('button', {
        class: 'ttab user', title: `${user.theory.address} — ${user.theory.title}\ncites ${user.units.map((u) => u.address).join(', ')}`,
        onclick: () => go(user.theory.address),
      }, h('span', { class: 'ttab-form', text: 'theory' }), h('span', { class: 'ttab-title' }, titleNodes(user.theory.title))))) : null;
    const field = h('div', { class: 'tb-field' },
      threads,
      rows.map((row) => h('div', { class: 'tb-row' }, row.map(cell))),
      base.length ? h('div', { class: 'tb-row base', title: 'Axioms hold the theory up' }, base.map(cell)) : null);
    const board = h('div', { class: 'theory-board' + (review ? ' review' : '') }, toolsEdge, field, usersEdge);

    // Ink: the open unit, its premises and users, the main results and objects; the rest recedes.
    const open = openUnit || null;
    let pointed = null;
    const paint = (focus) => {
      for (const [address, node] of nodes) {
        node.classList.remove('here', 'near', 'keep', 'far');
        node.classList.add(ink(byAddress.get(address), focus));
      }
      for (const group of threads.children) {
        const hot = focus && (group.dataset.from === focus || group.dataset.to === focus);
        group.classList.toggle('hot', Boolean(hot));
        group.classList.toggle('quiet', Boolean(focus) && !hot);
      }
    };
    field.addEventListener('pointerover', (event) => {
      const address = event.target.closest('.tb-unit')?.dataset.at ?? null;
      if (address === pointed) return;
      pointed = address;
      paint(pointed ?? open);
    });
    field.addEventListener('pointerleave', () => {
      pointed = null;
      paint(open);
    });

    // A thread runs from a premise down to the unit that cites it; from an axiom, up.
    const draw = () => {
      const box = field.getBoundingClientRect();
      if (!box.width) return;
      threads.setAttribute('width', box.width);
      threads.setAttribute('height', box.height);
      threads.setAttribute('viewBox', `0 0 ${box.width} ${box.height}`);
      threads.replaceChildren();
      const place = (address) => {
        const r = nodes.get(address)?.getBoundingClientRect();
        return r && { x: r.left - box.left + r.width / 2, t: r.top - box.top, b: r.bottom - box.top };
      };
      for (const unit of units) {
        if ([...hung.values()].some((list) => list.includes(unit.address))) continue;
        for (const premise of unit.cites || []) {
          const from = place(premise);
          const to = place(unit.address);
          if (!from || !to) continue;
          const up = from.t > to.b;
          const y1 = up ? from.t : from.b;
          const y2 = up ? to.b + 2 : to.t - 2;
          const mid = (y1 + y2) / 2;
          const group = svg('g', { class: 'tb-thread' });
          group.dataset.from = premise;
          group.dataset.to = unit.address;
          const d = `M ${from.x} ${y1} C ${from.x} ${mid}, ${to.x} ${mid}, ${to.x} ${y2}`;
          const s = up ? 1 : -1;
          group.append(svg('path', { d, class: 'line' }), svg('path', { d: `M ${to.x - 3.5} ${y2 + 5 * s} L ${to.x} ${y2} L ${to.x + 3.5} ${y2 + 5 * s}`, class: 'tip' }));
          threads.append(group);
        }
      }
      paint(pointed ?? open);
    };
    const scheduleDraw = onNextFrame(draw);
    setTimeout(scheduleDraw);
    new ResizeObserver(scheduleDraw).observe(field);
    paint(open);
    return board;
  }

  /** The Learn path of a theory: each main result after the units it needs that came before. */
  function theoryPath(theory) {
    const math = theory.model.math;
    const byAddress = new Map((math.order || []).map((unit) => [unit.address, unit]));
    const pass = (math.study || []).find((station) => station.pass === 'path');
    if (!pass || !pass.results.length) return null;
    const stop = (address, main) => {
      const unit = byAddress.get(address) || { form: '', title: address };
      return h('button', {
        class: 'tb-stop' + (main ? ' main' : ''),
        title: `Study ${unit.form} ${address} — ${unit.title}`,
        onclick: () => study.open(theory.address, 'learn', { unit: address, via: theory.model?.head?.address }).catch(fail),
      }, h('span', { class: 'tb-form', text: unit.form }), h('span', { class: 'tb-title' }, titleNodes(bareTitle(unit.title))));
    };
    return h('div', { class: 'tb-path', 'aria-label': 'Study path' },
      h('div', { class: 'mb-tray', text: 'Study path · each main result after what it needs' }),
      pass.results.map((result) => h('div', { class: 'tb-route' },
        result.path.map((address) => [stop(address), h('span', { class: 'tb-arrow', 'aria-hidden': 'true', text: '→' })]),
        stop(result.result, true))));
  }

  /** The reading-mode switch: one setting for the study desk and the theory board. */
  function readingSwitch(onChange) {
    return h('div', { class: 'seg sd-modes', role: 'tablist', 'aria-label': 'Reading mode' },
      Object.entries(READING).map(([mode, info]) => h('button', {
        role: 'tab', class: state.reading === mode ? 'on' : null, 'aria-selected': state.reading === mode ? 'true' : 'false',
        title: `${info.label} (${info.key}) — ${info.note}`,
        onclick: () => { if (state.reading !== mode) { setReading(mode); onChange(mode); } },
      }, info.label)));
  }

  /** The math block under a Theory Card or a unit in the reader. */
  function mathTools(card) {
    const model = card.model;
    if (isTheory(model) && model.head.address === card.address) {
      const holder = h('div', { class: 'tb-wrap' });
      const fill = () => holder.replaceChildren(...[
        h('div', { class: 'tb-bar' },
          h('div', { class: 'section-label', text: `Theory · ${model.math.units} unit${model.math.units === 1 ? '' : 's'} in dependency order` }),
          readingSwitch(fill)),
        theoryBoard(card, null),
        theoryPath(card),
        theoryFaults(model.math),
      ].filter(Boolean));
      fill();
      return holder;
    }
    if (!isUnit(model)) return null;
    const theories = model.math.theories || [];
    const holder = h('div', { class: 'tb-wrap' });
    if (theories.length) {
      // The theory around this unit, folded: it opens on this unit.
      const fold = h('details', { class: 'tb-fold' }, h('summary', {},
        h('span', { class: 'mb-tray', text: 'In theory' }), ' ', titleNodes(theories[0].title)));
      fold.open = store.get('zt-theory-fold') === '1';
      let filled = false;
      const fill = () => {
        if (filled || !fold.open) return;
        filled = true;
        cardAt(theories[0].address).then((theory) => {
          if (isTheory(theory.model)) fold.append(theoryBoard(theory, model.head.address));
        }).catch(fail);
      };
      fold.addEventListener('toggle', () => { store.set('zt-theory-fold', fold.open ? '1' : '0'); fill(); });
      fill();
      holder.append(fold);
    }
    return holder;
  }

  function theoryFaults(math) {
    const rows = [...(math.faults || []).map((f) => f.fix), ...(math.cycle || []).map((f) => f.fix), ...(math.forward || []).map((f) => f.note)];
    if (!rows.length) return null;
    return h('details', { class: 'mb-build' }, h('summary', { text: `Theory · ${rows.length} fault${rows.length === 1 ? '' : 's'}` }),
      rows.map((text) => h('p', { class: 'mb-reason fault' }, h('span', { class: 'note' }, titleNodes(text)))));
  }

  // ----------------------------------------------------------- study desk
  /**
   * The study desk: a unit's Cards taken out of the box onto a desk, one station at a time
   * (get_model's `math.study`). The focus Card lies in the centre, squared up and lifted; at
   * most three companions lie beside it in full ink; the Derivation slips of a step wait under
   * it; every other Card of the unit lies in a "+N" stack at the edge; the premises its proof
   * cites are tabs on the bottom edge. Moving to the next station slides the Cards that stay
   * to their new places, brings new ones out of the stack, and puts the others back on it. A
   * face-down Card shows its back with its title only: recall it, then turn it over.
   *
   * A run is one unit, or a whole theory (layout.js `theoryRun`: orient, each main result's
   * prerequisite path, connect, recall). From a step, the reader may study a lemma it cites:
   * the lemma's own stations take the desk, and its last station leads back to the same step.
   */
  const study = (() => {
    const desk = {
      node: null, run: null, revision: null, units: new Map(), stations: [], at: 0, turned: new Set(),
      cards: new Map(), labels: new Map(), fan: false, nest: [],
    };
    let studyGeneration = 0;
    const isOpen = () => Boolean(desk.node);
    const station = () => desk.stations[desk.at];

    function beginRead() {
      const generation = ++studyGeneration;
      const revision = cardRevision();
      const fingerprint = state.fingerprint;
      return { revision, current: () => generation === studyGeneration && revision === cardRevision()
        && fingerprint === state.fingerprint };
    }

    async function read(addresses, cards, current) {
      const missing = [...new Set(addresses)].filter((at) => at && !cards.has(at));
      const replies = await Promise.all(missing.map((at) => cardAt(at).catch(() => null)));
      if (!current()) return;
      for (const card of replies) if (card) cards.set(card.address, card);
    }

    /** Read a unit: its Model Card, its parts, and the Cards its stations lay beside them. */
    async function readUnit(head, { cards, units, labels }, current) {
      if (units.has(head)) return units.get(head);
      const card = cards.get(head) || await cardAt(head).catch(() => null);
      if (!current() || !card || !isUnit(card.model) || card.model.head.address !== head) return null;
      cards.set(head, card);
      const model = card.model;
      const members = [head, ...model.parts.map((part) => part.address)];
      const beside = (model.math.study || []).flatMap((s) => [...s.focus, ...s.companions, ...(s.details || [])]);
      await read([...members, ...beside], cards, current);
      if (!current()) return null;
      for (const [address, names] of unitLabels(members.map((at) => cards.get(at)).filter(Boolean))) labels.set(address, names);
      const facetOf = new Map(model.parts.map((part) => [part.address, part.facet || '']));
      const unit = { head, model, members, isPlan: (at) => /^(证明思路|proof plan)/i.test(facetOf.get(at) || '') };
      units.set(head, unit);
      return unit;
    }
    const unitStations = (head, mode) => {
      const unit = desk.units.get(head);
      return unit ? ZtLayout.studyStations(unit.model.math.study, mode, head, unit.isPlan).map((s) => ({ ...s, unit: head })) : [];
    };

    /**
     * Open the desk on a unit (any of its Cards) or a Theory Card. `options.unit` starts a
     * theory run at the first station of that unit.
     */
    async function open(address, mode, options = {}) {
      const { revision, current } = beginRead();
      const active = state.card?.address === address ? state.card : null;
      const activeVia = active?.model?.head?.address;
      const via = options.via ?? activeVia;
      const card = active && via === activeVia && sameContentRevision(active, revision) ? active
        : await cardAt(address, { via }).catch((error) => { if (current()) throw error; return null; });
      if (!current()) return;
      const model = card.model;
      const theory = isTheory(model) && model.head.address === address;
      if (!theory && !isUnit(model)) { toast(`${address} is in no mathematical unit or theory`, 'err'); return; }
      // Keep the visible desk intact until the new run is ready to replace it.
      const next = { cards: new Map([[card.address, card]]), units: new Map(), labels: new Map() };
      let run;
      if (theory) {
        run = { kind: 'theory', head: address, math: model.math };
        await Promise.all((model.math.order || []).map((unit) => readUnit(unit.address, next, current)));
        if (!current()) return;
        const connect = (model.math.study || []).find((s) => s.pass === 'connect');
        await read((connect?.users || []).filter(Boolean), next.cards, current);
      } else {
        const unit = await readUnit(model.head.address, next, current);
        if (!unit) return;
        run = { kind: 'unit', head: unit.head };
      }
      if (!current()) return;
      if (mode) setReading(mode);
      Object.assign(desk, next, { revision, run, turned: new Set(), fan: false, nest: [] });
      plan();
      const at = options.unit
        ? desk.stations.findIndex((s) => s.unit === options.unit)
        : address === desk.run.head ? 0 : desk.stations.findIndex((s) => s.focus.includes(address));
      if (at > 0) desk.at = at;
      if (!desk.node) {
        desk.node = h('section', { class: 'sd', role: 'dialog', 'aria-label': 'Study desk' });
        document.body.append(desk.node);
        // Pointing at a label also lifts the Cards in the stack that use it.
        wireLabels(desk.node, { onLift: (label, on) => {
          const stack = desk.node?.querySelector('.sd-fold');
          if (!stack) return;
          const any = [...stack.querySelectorAll('.sd-fslip')].some((slip) => (slip.dataset.labels || '').split(' ').includes(label));
          stack.classList.toggle('peek', on && any);
        } });
        requestAnimationFrame(() => desk.node?.classList.add('open'));
      }
      render(null);
    }

    function plan() {
      const mode = state.reading;
      desk.nest = [];
      desk.stations = desk.run.kind === 'theory'
        ? ZtLayout.theoryRun(desk.run.math, desk.run.head, mode, (unit) => unitStations(unit, mode))
        : unitStations(desk.run.head, mode);
      desk.at = 0;
    }

    /** A lemma the open step cites can be studied in place: not the unit on the desk, not one already open. */
    function canEnter(card) {
      if (!isOpen() || !card || card.form !== 'lemma' || !isUnit(card.model) || card.model.head.address !== card.address) return false;
      const open = new Set([station()?.unit, ...desk.nest.map((frame) => frame.unit)]);
      return !open.has(card.address);
    }

    /** Step into a lemma's own short study order; the Cards come out of the pulled-out lemma. */
    async function enter(head, from) {
      if (!isOpen() || desk.revision !== cardRevision()) return;
      const { current } = beginRead();
      const unit = await readUnit(head, desk, current);
      if (!current()) return;
      const stations = unit ? unitStations(head, state.reading).filter((s) => s.pass !== 'connect') : [];
      if (!stations.length) { toast(`${head} has no study order`, 'err'); return; }
      const before = measure(from);
      desk.nest.push({ stations: desk.stations, at: desk.at, unit: station().unit, lemma: head });
      desk.stations = stations;
      desk.at = 0;
      desk.fan = false;
      render(before);
    }
    /** Back to the step the lemma was opened from; the lemma's Cards go back under its tab. */
    function leave() {
      const frame = desk.nest.pop();
      if (!frame) return;
      const before = measure(null, frame.lemma);
      desk.stations = frame.stations;
      desk.at = frame.at;
      desk.fan = false;
      render(before);
    }

    function close() {
      studyGeneration++;
      const node = desk.node;
      if (!node) return;
      desk.node = null;
      dropBack();
      node.classList.remove('open');
      setTimeout(() => node.remove(), 260);
    }

    function go_(at) {
      if (at < 0 || at >= desk.stations.length || at === desk.at) return;
      const before = measure();
      desk.at = at;
      desk.fan = false;
      render(before);
    }
    const forward = () => (desk.at === desk.stations.length - 1 && desk.nest.length ? leave() : go_(desk.at + 1));
    const backward = () => (desk.at === 0 && desk.nest.length ? leave() : go_(desk.at - 1));

    const turnKey = (address) => `${state.reading}:${desk.nest.length}:${desk.at}:${address}`;
    function turn(address) {
      desk.turned.add(turnKey(address));
      for (const node of desk.node.querySelectorAll(`.sd-card[data-at="${CSS.escape(address)}"].down`)) node.classList.remove('down');
    }
    const isDown = (s, address) => s.face_down && s.focus.includes(address) && !desk.turned.has(turnKey(address));

    /** One Card as an index card on the desk. `as`: focus or companion. */
    function deskCard(address, as, s) {
      const card = desk.cards.get(address);
      if (!card) return null;
      // A Model Card of a unit or a theory: this station's own, or another lying beside it as a tool.
      const head = Boolean(card.model && card.model.head && card.model.head.address === address && card.form);
      const own = address === s.unit;
      const md = h('div', { class: 'md' });
      md.innerHTML = card.html;
      let lean = false;
      if (head) {
        // The statement as a tool, the motive alone before the statement is met, or the whole Model Card.
        const meetsMotive = own && as === 'companion' && s.pass === 'meet'
          && !desk.stations.slice(0, desk.at).some((other) => other.unit === s.unit && other.focus.includes(address));
        if (s.lookup || !own || (as === 'companion' && !meetsMotive)) lean = !keepSections(md, 'statement');
        else if (meetsMotive) lean = !keepSections(md, 'motive');
        chipLabels(md);
      }
      wireMarkdown(md, { card, cardId: null, coordId: null, fingerprint: null, canEdit: false, mode: PORTABLE ? 'portable' : 'preview' });
      const down = as === 'focus' && isDown(s, address);
      const labels = head ? '' : desk.labels.get(address) || [...labelsOf(card)].join(' ');
      const crux = s.crux && as === 'focus';
      const facet = head ? null : card.facet;
      const back = facet && /^(假设作用|hypothesis role)/i.test(facet) && labels
        ? `Why ${labels.split(' ')[0]}?` : null;
      const node = h('article', {
        class: `sd-card ${as}${head ? ' head' : ''}${down ? ' down' : ''}${crux ? ' crux' : ''}${card.emphasis === 'core' ? ' core' : ''}`,
        dataset: { at: address, labels: labels || null },
      },
        h('div', { class: 'sd-flip' },
          h('div', { class: 'sd-face front' },
            h('header', { class: 'sd-head' },
              head ? typeStamp(card.type, null, null, null, card.level, card.form) : h('span', { class: 'sd-facet' }, titleNodes(facetLabel(facet))),
              crux ? h('span', { class: 'sd-crux', title: 'The crux step: the idea of the proof', text: 'crux' }) : null,
              labels && !head ? h('span', { class: 'sd-uses', title: 'The labels this Card uses' }, labels.split(' ').map((label) => h('span', { class: 'lchip small', tabindex: '0', dataset: { label }, text: label }))) : null,
              placeStamps(address, ({ list }) => {
                const current = desk.cards.get(address) ?? card;
                const home = list.find((place) => place.home);
                if (!node.isConnected || (home && !sameCardIdentity(current, home))) return;
                applyCardAppearance($('.sd-face.front', node), cardAppearance(current, { station: home }));
              }),
              h('button', { class: 'open-btn', type: 'button', title: 'Open this Card in the reader', text: 'Open', onclick: () => { close(); go(address); } })),
            h('h3', { class: 'sd-title' }, titleNodes(card.title || address)),
            lean && as !== 'focus' ? null : md),
          down ? h('div', { class: 'sd-face back', 'aria-label': 'Face down' },
            h('span', { class: 'sd-back-title' }, back || titleNodes(head ? card.title : bareTitle(card.title))),
            h('span', { class: 'sd-back-hint', text: head ? 'Recall the hypotheses and the conclusion, then turn it over' : 'Recall it, then turn it over' }),
            h('kbd', { text: 'Space' })) : null));
      applyCardAppearance($('.sd-face.front', node), cardAppearance(card));
      if (down) node.addEventListener('click', (event) => { if (!event.target.closest('button')) turn(address); });
      return node;
    }

    function refreshAppearance() {
      const { node, cards } = desk;
      if (!node) return;
      const revision = cardRevision();
      const fingerprint = state.fingerprint;
      const currentRevision = () => revision === cardRevision() && fingerprint === state.fingerprint;
      const stale = new Set();
      for (const el of node.querySelectorAll('.sd-card[data-at]')) {
        const at = el.dataset.at;
        const card = cards.get(at);
        if (!card) continue;
        applyCardAppearance($('.sd-face.front', el), cardAppearance(mergeCardSummary(card, at)));
        if (!PORTABLE && staleAppearance(card.archive_revision)) stale.add(at);
      }
      for (const at of stale) {
        cardAt(at, { via: cards.get(at)?.model?.head?.address }).then((card) => {
          if (desk.node !== node || desk.cards !== cards || !currentRevision() || staleAppearance(card.archive_revision)) return;
          const prior = cards.get(at);
          if (!sameCardIdentity(prior, card)) return;
          cards.set(at, card);
          for (const el of node.querySelectorAll(`.sd-card[data-at="${CSS.escape(at)}"]`)) {
            applyCardAppearance($('.sd-face.front', el), cardAppearance(card));
          }
        }).catch(() => { /* the desk keeps its last available face */ });
      }
    }

    /** Where the run stands: the run, the units the reader stepped in from, the station's unit. */
    function trail(s) {
      const units = [desk.run.head];
      for (const frame of desk.nest) if (frame.unit !== units[units.length - 1]) units.push(frame.unit);
      if (s.unit !== units[units.length - 1]) units.push(s.unit);
      return h('div', { class: 'sd-unit' }, units.map((address, at) => {
        const card = desk.cards.get(address);
        if (!card) return null;
        const last = at === units.length - 1;
        return [at ? h('span', { class: 'sd-crumb-sep', 'aria-hidden': 'true', text: '›' }) : null,
          h('span', { class: 'sd-crumb' + (last ? ' here' : '') }, typeStamp(card.type, null, null, null, card.level, card.form),
            h('span', { class: 'sd-unit-title' }, titleNodes(at ? bareTitle(card.title) : card.title)))];
      }));
    }

    /** The track: one group of dots per pass, or, in a theory run, per unit on its path. */
    function track() {
      const theoryRun = desk.run.kind === 'theory' && !desk.nest.length;
      const keyOf = (s) => (theoryRun && s.unit !== desk.run.head ? 'u:' + s.unit : 'p:' + s.pass);
      const groups = [];
      desk.stations.forEach((s, at) => {
        if (!groups.length || groups[groups.length - 1].key !== keyOf(s)) groups.push({ key: keyOf(s), first: s, stops: [] });
        groups[groups.length - 1].stops.push(at);
      });
      const nameOf = (group) => {
        if (group.key.startsWith('p:')) return h('span', { class: 'sd-pass-name', text: PASSES[group.first.pass] || group.first.pass });
        const card = desk.cards.get(group.first.unit);
        return h('span', { class: 'sd-pass-name unit', title: card ? `${card.form} ${card.address} — ${card.title}` : group.first.unit },
          h('b', { text: card?.form || 'unit' }), ' ', card ? titleNodes(bareTitle(card.title)) : null);
      };
      const lemma = desk.nest.length ? desk.cards.get(desk.nest[desk.nest.length - 1].lemma) : null;
      return h('nav', { class: 'sd-track' + (theoryRun ? ' run' : ''), 'aria-label': 'Stations' },
        lemma ? h('span', { class: 'sd-pass sd-inset', title: 'Studying a lemma the step cites; its last station leads back to the step' },
          h('span', { class: 'sd-pass-name', text: 'Lemma' })) : null,
        groups.map((group) => h('span', { class: 'sd-pass' + (group.stops.includes(desk.at) ? ' on' : '') },
          nameOf(group),
          group.stops.map((at) => h('button', {
            class: 'sd-dot' + (at === desk.at ? ' on' : at < desk.at ? ' past' : '') + (desk.stations[at].crux ? ' crux' : ''),
            title: `${PASSES[desk.stations[at].pass] || desk.stations[at].pass} · ${desk.stations[at].focus.map((a) => facetLabel(desk.cards.get(a)?.facet) || (a === desk.stations[at].unit ? 'statement' : bareTitle(desk.cards.get(a)?.title || a))).join(' + ')}`,
            'aria-current': at === desk.at ? 'step' : null,
            onclick: () => go_(at),
          })))));
    }

    function render(before) {
      const s = station();
      const unit = desk.units.get(s.unit);
      const shown = new Set([...s.focus, ...s.companions, ...(s.details || [])]);
      // The rest of the station's unit lies in the stack; at a theory station, the theory's other units.
      const all = unit ? unit.members : (desk.run.math?.order || []).map((u) => u.address);
      const folded = all.filter((at) => !shown.has(at) && desk.cards.has(at));
      const companions = s.companions.map((at) => deskCard(at, 'companion', s)).filter(Boolean);
      const left = companions.filter((_, at) => at % 2 === 1);
      const right = companions.filter((_, at) => at % 2 === 0);

      const fold = folded.length ? h('div', { class: 'sd-fold' + (desk.fan ? ' fanned' : '') },
        h('div', { class: 'sd-fan' }, folded.map((at) => {
          const card = desk.cards.get(at);
          const head = card.form && card.model?.head?.address === at;
          return h('button', {
            class: 'sd-fslip', dataset: { at, labels: head ? null : desk.labels.get(at) || null },
            title: `${at} — ${card.title}\nPull it out of the stack`,
            onclick: (event) => pullOut(at, event.currentTarget).catch(fail),
          }, h('span', { class: 'sd-facet' }, titleNodes(head ? card.form : facetLabel(card.facet))), h('span', { class: 'sd-fslip-title' }, titleNodes(bareTitle(card.title))));
        })),
        h('button', {
          class: 'sd-stack', title: `${folded.length} more Card${folded.length === 1 ? '' : 's'} ${unit ? 'of this unit' : 'of this theory'}, face down in a stack`,
          onclick: () => { desk.fan = !desk.fan; desk.node.querySelector('.sd-fold').classList.toggle('fanned', desk.fan); },
        }, h('span', { text: `+${folded.length}` }))) : null;

      const focus = s.focus.map((at) => deskCard(at, 'focus', s)).filter(Boolean);
      const details = (s.details || []).map((at) => {
        const card = desk.cards.get(at);
        if (!card) return null;
        return h('details', { class: 'sd-slip', dataset: { at, labels: desk.labels.get(at) || null } },
          h('summary', {}, h('span', { class: 'sd-facet' }, titleNodes(facetLabel(card.facet))), ' ', titleNodes(bareTitle(card.title))),
          (() => { const md = h('div', { class: 'md' }); md.innerHTML = card.html; wireMarkdown(md, readOnlyMarkdown(card)); return md; })());
      }).filter(Boolean);
      const anyDown = focus.some((node) => node.classList.contains('down'));
      const frame = desk.nest[desk.nest.length - 1];
      const stepCard = frame && desk.cards.get(frame.stations[frame.at].focus[0]);
      const last = desk.at === desk.stations.length - 1;

      desk.node.replaceChildren(
        h('header', { class: 'sd-bar' },
          trail(s),
          frame ? h('button', {
            class: 'btn sd-return', title: `Back to the step ${stepCard ? bareTitle(stepCard.title) : ''} (Esc)`, onclick: leave,
          }, '↩ Back to the step') : null,
          readingSwitch(() => { plan(); render(null); }),
          h('button', { class: 'icon-btn sd-close', title: 'Put the cards back in the box (Esc)', 'aria-label': 'Close the study desk', onclick: close },
            h('span', { 'aria-hidden': 'true', text: '×' }))),
        track(),
        h('div', { class: 'sd-surface' },
          h('div', { class: 'sd-spread' + (focus.length > 1 ? ' pair' : '') },
            h('div', { class: 'sd-side left' }, left),
            h('div', { class: 'sd-center' }, h('div', { class: 'sd-focus' }, focus), details.length ? h('div', { class: 'sd-slips' }, details) : null),
            h('div', { class: 'sd-side right' }, right)),
          fold),
        h('footer', { class: 'sd-foot' },
          h('button', { class: 'btn', disabled: desk.at === 0 && !frame, onclick: backward }, desk.at === 0 && frame ? '↩ Back to the step' : '← Back'),
          s.tools && s.tools.length ? h('div', { class: 'sd-tabs', 'aria-label': 'Cited premises' }, s.tools.map((tool) => toolTab(tool))) : h('div', { class: 'sd-tabs' }),
          anyDown ? h('button', { class: 'btn', onclick: () => s.focus.forEach(turn) }, 'Turn over', h('kbd', { text: 'Space' })) : null,
          h('button', { class: 'btn primary', disabled: last && !frame, onclick: forward }, last && frame ? 'Back to the step ↩' : 'Next →')),
      );
      // The statement's chips cue the labels the focus uses, and the clause a non-example fails.
      const cued = new Set();
      const cue = (at) => (desk.labels.get(at) || '').split(' ').forEach((label) => label && cued.add(label));
      for (const at of s.focus) if (at !== s.unit) cue(at);
      for (const at of s.companions) if (/^(非例|反例|non-example|counterexample)/i.test(desk.cards.get(at)?.facet || '')) cue(at);
      for (const chip of desk.node.querySelectorAll('.sd-card.head .md .lchip')) chip.classList.toggle('cue', cued.has(chip.dataset.label));
      if (before) slideFrom(before);
    }

    // Motion: the Cards that stay slide to their new places; new Cards come off the stack (or
    // out of the lemma the reader pulled out); the Cards that leave go back onto the stack (or
    // under the lemma's tab). FLIP.
    function measure(origin, sinkAt) {
      const rects = new Map();
      for (const node of desk.node.querySelectorAll('.sd-card')) rects.set(node.dataset.at, { rect: node.getBoundingClientRect(), node });
      const stack = desk.node.querySelector('.sd-stack');
      return { rects, stack: stack ? stack.getBoundingClientRect() : null, origin, sinkAt };
    }
    function slideFrom(before) {
      const stack = desk.node.querySelector('.sd-stack')?.getBoundingClientRect() || before.stack;
      const source = before.origin || stack;
      const tab = before.sinkAt && desk.node.querySelector(`.sd-tabs .ttab[data-at="${CSS.escape(before.sinkAt)}"]`);
      const sink = tab ? tab.getBoundingClientRect() : stack;
      const stays = new Set();
      for (const node of desk.node.querySelectorAll('.sd-card')) {
        const now = node.getBoundingClientRect();
        const was = before.rects.get(node.dataset.at)?.rect;
        stays.add(node.dataset.at);
        const from = was || source;
        if (!from) continue;
        const scale = was ? 1 : before.origin ? Math.min(1, before.origin.width / now.width) : 0.35;
        node.animate([
          { transform: `translate(${from.left - now.left}px, ${from.top - now.top}px) scale(${scale})`, opacity: was ? 1 : before.origin ? 0.6 : 0, transformOrigin: 'top left' },
          { transform: 'none', opacity: 1, transformOrigin: 'top left' },
        ], { duration: 380, easing: 'cubic-bezier(.3, .7, .25, 1)' });
      }
      if (!sink) return;
      for (const [address, { rect, node }] of before.rects) {
        if (stays.has(address)) continue;
        const ghost = node.cloneNode(true);
        ghost.classList.add('sd-ghost');
        Object.assign(ghost.style, { left: rect.left + 'px', top: rect.top + 'px', width: rect.width + 'px', height: rect.height + 'px' });
        document.body.append(ghost);
        const motion = ghost.animate([
          { transform: 'none', opacity: 1 },
          { transform: `translate(${sink.left - rect.left}px, ${sink.top - rect.top}px) scale(.25)`, opacity: 0 },
        ], { duration: 340, easing: 'cubic-bezier(.4, 0, .6, 1)', fill: 'forwards' });
        motion.onfinish = () => ghost.remove();
      }
    }

    function key(event) {
      if (event.key === 'Escape') {
        event.preventDefault();
        if (pullout.node) dropBack(); else if (desk.nest.length) leave(); else close();
        return true;
      }
      if (isTyping(event.target) || event.ctrlKey || event.metaKey || event.altKey) return false;
      switch (event.key) {
        case 'ArrowRight': case 'PageDown': case 'j': event.preventDefault(); forward(); return true;
        case 'ArrowLeft': case 'PageUp': case 'k': event.preventDefault(); backward(); return true;
        case ' ': case 'Enter':
          if (event.target.closest?.('a, button, summary, .ttab')) return false;
          event.preventDefault();
          station().focus.forEach(turn);
          return true;
        default: {
          const mode = Object.keys(READING).find((one) => READING[one].key === event.key);
          if (mode) {
            event.preventDefault();
            setReading(mode);
            plan();
            render(null);
          }
          return true;
        }
      }
    }

    return { open, close, key, isOpen, canEnter, enter, refreshAppearance };
  })();

  const readOnlyMarkdown = (card = null) => ({
    card, cardId: null, coordId: null, fingerprint: null, canEdit: false,
    mode: PORTABLE ? 'portable' : 'preview',
  });

  const canEditFigure = (ctx) => Boolean(!PORTABLE && ctx?.mode === 'saved' && ctx.canEdit
    && ctx.cardId && ctx.fingerprint && ctx.imageIndex != null && ctx.sha);

  const figureReloads = new Map();
  function figureUrl(sha) {
    if (PORTABLE) return PORTABLE.figure(sha);
    const reload = figureReloads.get(sha);
    return '/artifact/' + sha + (reload ? '?reload=' + reload : '');
  }

  function wireMarkdown(root, ctx = null) {
    ctx ??= readOnlyMarkdown();
    typeset(root);
    wireCharts(root);
    printCharts(root);
    // Figures: a print clipped to the card. One the archive lacks recedes to a quiet gap.
    for (const figure of root.querySelectorAll('.zt-figure')) {
      const image = figure.querySelector('img');
      const rawIdx = figure.dataset.imageIndex;
      const imageIndex = rawIdx != null && /^\d+$/.test(rawIdx) ? Number(rawIdx) : null;
      const figureCtx = { ...ctx, imageIndex, sha: figure.dataset.artifact || '' };
      const altText = image?.alt ?? figure.querySelector('.zt-figcaption')?.textContent ?? '';
      const lost = () => {
        if (figure.classList.contains('missing')) return;
        figure.classList.add('missing');
        const gap = h('span', { class: 'zt-figure-gap', text: PORTABLE ? 'figure not in this export' : 'figure not in this archive' });
        if (image) image.replaceWith(gap);
        else figure.prepend(gap);
        if (!canEditFigure(figureCtx)) return;
        figure.classList.add('editable');
        figure.setAttribute('role', 'button');
        figure.tabIndex = 0;
        figure.title = 'Broken figure — click to replace or remove';
        const open = (event) => {
          event.preventDefault();
          event.stopPropagation();
          showFigure(figureCtx.sha, altText, { ...figureCtx, coordId: figureCtx.coordId ?? currentCoordId(), missing: true });
        };
        figure.addEventListener('click', open);
        figure.addEventListener('keydown', (event) => {
          if (event.key === 'Enter' || event.key === ' ') open(event);
        });
      };
      if (!figureCtx.sha || !image) { lost(); continue; }
      if (!PORTABLE && figureReloads.has(figureCtx.sha)) image.src = figureUrl(figureCtx.sha);
      image.addEventListener('error', lost, { once: true });
      if (image.complete && image.naturalWidth === 0 && image.src) { lost(); continue; }
      image.addEventListener('click', (event) => {
        event.preventDefault();
        event.stopPropagation();
        showFigure(figureCtx.sha, image.alt, { ...figureCtx, coordId: figureCtx.coordId ?? currentCoordId(), missing: false });
      });
      image.title = 'Open figure';
    }
    // Link chips carry their target's title and (for Model parts) facet, both of which may hold TeX.
    for (const label of root.querySelectorAll('.zt-link-title, .zt-link-facet')) {
      if (label.textContent.includes('$')) label.replaceChildren(...titleNodes(label.textContent));
    }
    const card = ctx.card;
    const targetWorkspaces = new Map(((card ?? state.card)?.outbound || []).map((link) => [link.address, link.workspace]));
    for (const anchor of root.querySelectorAll('a[href]')) {
      const href = anchor.getAttribute('href');
      if (!/^#\/(card|place|conn)\/.+$/.test(href)) {
        anchor.target = '_blank';
        anchor.rel = 'noopener noreferrer';
        continue;
      }
      if (anchor.classList.contains('zt-link')) {
        let canonical;
        try { canonical = CONN.parseHash(href).value; } catch { continue; }
        const legacy = (anchor.dataset.target == null || anchor.dataset.meaning == null)
          ? window.ZtPortableRules?.linkFacts(href, anchor.getAttribute('title')) : null;
        const target = anchor.dataset.target ?? legacy?.target ?? canonical;
        const meaning = anchor.dataset.meaning ?? legacy?.meaning;
        const targetWorkspace = targetWorkspaces.get(canonical) || targetWorkspaces.get(target) || nodeWorkspace(canonical);
        anchor.dataset.target ??= target;
        anchor.dataset.canonical = canonical;
        const here = card?.workspace || state.workspace;
        const cross = targetWorkspace && targetWorkspace !== here ? targetWorkspace : null;
        if (cross) anchor.classList.add('cross', cross);
        // A quiet Term link keeps its meaning and address and adds the Workspace to them; an
        // ordinary chip shows its address (a Model part's chip its facet, with the address as the
        // tooltip), so its title adds the Workspace to what it already has.
        if (anchor.classList.contains('zt-term')) wireTermLink(anchor, cross, target, meaning);
        else if (cross) anchor.title = anchor.title ? `${wsLabel(cross)} workspace · ${anchor.title}` : `${wsLabel(cross)} workspace`;
      }
      const follow = (event) => {
        if (event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return;
        event.preventDefault();
        if (location.hash === href) route();
        else location.hash = href;
      };
      anchor.addEventListener('click', follow);
      anchor.addEventListener('keydown', (event) => {
        if (event.key !== ' ' || event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return;
        event.stopPropagation();
        follow(event);
      });
    }
  }

  /** The words a quiet Term link's slip holds (S13, #156): the list row's short meaning, the
   *  target address, and the Workspace when the link crosses into the other one. */
  function termTipParts(meaning, target, workspaceLabel) {
    return { meaning: meaning || '', address: target || '', workspace: workspaceLabel ? `${workspaceLabel} workspace` : '' };
  }

  let termTipSeq = 0;
  /** A quiet Term link (S13, #156; design 15.2): the authored word in the prose with a small slip
   *  under it that names the list row's meaning and the address. The slip shows on hover and on
   *  keyboard focus by CSS alone; it replaces the browser's own title tooltip and is the link's
   *  accessible description. Enter follows the link as any link does, and Space does too. */
  function wireTermLink(anchor, cross, target, meaning) {
    const parts = termTipParts(meaning, target, cross ? wsLabel(cross) : '');
    const id = `zt-term-tip-${++termTipSeq}`;
    anchor.append(h('span', { class: 'zt-term-tip', id, 'aria-hidden': 'true' },
      parts.meaning ? h('span', { class: 'zt-term-meaning' }, titleNodes(parts.meaning)) : null,
      h('span', { class: 'zt-term-addr', text: parts.address }),
      parts.workspace ? h('span', { class: 'zt-term-ws', text: parts.workspace }) : null));
    anchor.removeAttribute('title');
    anchor.setAttribute('aria-describedby', id);
    // The slip stays on the card: before it shows, it is narrowed to the card and slid left
    // when the word sits near the card's right edge.
    const fit = () => {
      const tip = anchor.querySelector('.zt-term-tip');
      const sheet = (anchor.closest('.md') || anchor.parentElement).getBoundingClientRect();
      anchor.style.setProperty('--tip-max', `${Math.max(120, Math.floor(sheet.width - 16))}px`);
      anchor.style.setProperty('--tip-shift', '0px');
      const box = tip.getBoundingClientRect();
      const over = box.right - (sheet.right - 8);
      const room = box.left - (sheet.left + 8);
      anchor.style.setProperty('--tip-shift', `${over > 0 ? -Math.min(over, Math.max(0, room)) : 0}px`);
    };
    anchor.addEventListener('pointerenter', fit);
    anchor.addEventListener('focus', fit);
  }

  /** The quiet head metadata of a Term Card (S13, #156): its computed role in words and the list
   *  it is filed in, or null for a Card of another type. */
  function termFactsText(facts) {
    if (!facts || !facts.role) return null;
    const role = { list: 'Term list', card: 'Term head', part: 'Term part', unfiled: 'Unfiled Term' }[facts.role] || 'Term';
    const list = facts.role !== 'list' && facts.list && facts.list.address ? facts.list : null;
    return { role, list, note: facts.role === 'unfiled' ? 'in no Term list' : list ? 'filed in' : '' };
  }

  /** The Term facts as one quiet pencil line under the title; the list's name opens the list. */
  function termFactsLine(card) {
    const facts = termFactsText(card.term_facts);
    if (!facts) return null;
    return h('p', { class: 'term-facts' },
      h('span', { class: 'term-role', text: facts.role }),
      facts.note ? ` · ${facts.note}` : null,
      facts.list ? [' ', h('button', {
        class: 'term-list', title: `Open the Term list ${facts.list.address}`,
        onclick: () => go(facts.list.address),
      }, titleNodes(facts.list.title || facts.list.address)), ' ', h('span', { class: 'term-list-addr', text: facts.list.address })] : null);
  }

  function renderAll() {
    renderTopbar();
    if (state.overview) renderRail();
    renderStage();
    paintReader();
  }

  // ---------------------------------------------------------------- dialogs
  const layers = [];

  /** Open a dialog layer; dialogs stack, so a confirmation can sit over the editor. */
  function openOverlay(dialog) {
    const overlay = $('#overlay');
    const layer = h('div', { class: 'layer' }, dialog);
    overlay.append(layer);
    overlay.hidden = false;
    layers.push(layer);
    state.editing = true;
    return () => {
      const index = layers.indexOf(layer);
      if (index < 0) return;
      layers.splice(index, 1);
      layer.remove();
      overlay.hidden = !layers.length;
      state.editing = layers.length > 0;
    };
  }

  const STARTER_SURFACES = [
    { name: 'Revisit', fill: '#f7d6dc', edge: '#8b1e2f', svg: null },
    { name: 'Compare', fill: '#dbeafe', edge: '#1e40af', svg: null },
    { name: 'Question', fill: '#fef3c7', edge: '#92400e', svg: null },
    { name: 'Core', fill: '#dcfce7', edge: '#166534', svg: null },
  ];

  const STARTER_ICONS = [
    ['Egypt', '<path d="M2 20L12 4L22 20ZM12 4L15 20" fill="none" stroke="currentColor" stroke-width="2"/>'],
    ['Biography', '<circle cx="12" cy="7" r="4" fill="currentColor"/><path d="M3 21C3 10 21 10 21 21Z" fill="currentColor"/>'],
    ['Primary Source', '<path d="M5 3H19V16H21V19C21 21 19 22 17 22H6C4 22 3 20 3 18V4C3 2 7 2 7 4V16H19M10 7H16M10 11H16" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round"/>'],
    ['Law', '<path d="M12 3V21M7 21H17M4 7H20M4 7L1 15H7ZM20 7L17 15H23Z" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round"/>'],
    ['Economy', '<circle cx="12" cy="12" r="9" fill="none" stroke="currentColor" stroke-width="2"/><path d="M12 6V18M8 9H16M8 15H16" fill="none" stroke="currentColor" stroke-width="2"/>'],
    ['Religion', '<path d="M2 8L12 2L22 8ZM4 21H20M6 11V18M12 11V18M18 11V18" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round"/>'],
    ['Geography', '<circle cx="12" cy="12" r="9" fill="none" stroke="currentColor" stroke-width="2"/><path d="M16 7L14 14L7 17L10 10Z" fill="currentColor"/>'],
    ['Method', '<path d="M3 19L11 4L19 19ZM11 4L22 12L19 19M3 19H19" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round"/>'],
    ['Diamond', '<path d="M12 2L22 12L12 22L2 12Z" fill="currentColor"/>'],
    ['Star', '<path d="M12 2L15 9L23 9L17 14L19 22L12 17L5 22L7 14L1 9L9 9Z" fill="currentColor"/>'],
  ].map(([name, icon]) => ({ name, fill: null, edge: null, svg: `<svg viewBox="0 0 24 24">${icon}</svg>` }));

  function canStyleTree(tree) {
    const meta = state.treeMeta.get(tree.tree_id ?? tree.tree);
    return !PORTABLE && (tree.can_style_tree ?? meta?.can_style_tree) === true;
  }

  function openTreeAppearance(tree) {
    if (!canStyleTree(tree)) return;
    const meta = state.treeMeta.get(tree.tree_id ?? tree.tree);
    return openStylePicker({
      tree: true, workspace: tree.workspace ?? meta?.workspace,
      treeId: tree.tree_id ?? meta?.tree_id,
      selected: styleId(resolveTreeStyle(tree)),
      path: 'tree/style', target: { tree: tree.tree_id ?? meta?.tree_id ?? tree.tree },
    });
  }

  function openCardStyle(card) {
    if (PORTABLE || !card?.can_style_card) return;
    return openStylePicker({
      workspace: card.workspace, card, target: { at: card.card_id ?? card.address },
    });
  }

  function wireCardStyle(el, targetOf) {
    if (PORTABLE) return;
    const open = (event) => {
      if (event.target.closest('.open-tab, .stamp, .put-back, .more-places')) return;
      const target = targetOf();
      const verifyIdentity = typeof target !== 'string';
      const { at, cardId: expectedCardId } = verifyIdentity ? target ?? {} : { at: target };
      if (!at) return;
      event.preventDefault();
      event.stopPropagation();
      const generation = archiveReadGeneration;
      api('card?at=' + enc(at)).then((card) => {
        if (generation !== archiveReadGeneration) return;
        if (verifyIdentity && (!expectedCardId || card?.card_id !== expectedCardId)) return;
        rememberCardAppearance(card);
        return openCardStyle(card);
      }).catch(fail);
    };
    el.addEventListener('contextmenu', open);
    el.addEventListener('keydown', (event) => {
      if (event.key === 'ContextMenu' || (event.shiftKey && event.key === 'F10')) open(event);
    });
  }

  function openStyleDialog(dialog, first) {
    const previous = document.activeElement;
    const remove = openOverlay(dialog);
    const close = () => {
      remove();
      if (previous?.isConnected) previous.focus();
    };
    dialog.addEventListener('keydown', (event) => {
      if (event.key === 'Escape') {
        event.preventDefault();
        event.stopPropagation();
        if (!dialog.hasAttribute('aria-busy')) close();
      } else if (event.key === 'Tab') {
        const controls = [...dialog.querySelectorAll('button:enabled, input:enabled, textarea:enabled')].filter((control) => control.tabIndex >= 0);
        const firstControl = controls[0];
        const last = controls.at(-1);
        if (!firstControl || document.activeElement === (event.shiftKey ? firstControl : last)) {
          event.preventDefault();
          (event.shiftKey ? last : firstControl)?.focus();
        }
      }
    });
    first.focus();
    return close;
  }

  async function styleLibrary(workspace) {
    // The full library also tells the appearance cache which definitions were deleted.
    for (let attempt = 0; attempt < 2; attempt++) {
      const generation = appearanceResetGeneration;
      const { styles, archive_revision: revision, appearance_writes: writes } = await api('styles');
      requireCoherent(generation === appearanceResetGeneration);
      if (replaceStyles(new Map(styles.map((style) => [styleId(style), style])), revision)) {
        if (writes > (state.appearanceWrites ?? 0)) await syncAppearanceBindings();
        requireCoherent(generation === appearanceResetGeneration);
        return styles.filter((style) => style.workspace === workspace);
      }
    }
    requireCoherent(false);
  }

  let appearanceQueue = Promise.resolve();
  let appearanceResetGeneration = 0;

  function enqueueAppearance(change) {
    const generation = appearanceResetGeneration;
    const pending = appearanceQueue.then(() => {
      requireCoherent(generation === appearanceResetGeneration);
      return change();
    });
    appearanceQueue = pending.catch(() => {});
    return pending;
  }

  function takeAppearanceStamp({ archive_revision: revision, appearance_writes: writes }) {
    if (revision != null) {
      appearance.revision = Math.max(appearance.revision ?? -1, revision);
      appearance.definitionBaseline = Math.max(appearance.definitionBaseline ?? -1, revision);
      if (state.revision == null || revision > state.revision) state.revision = revision;
    }
    if (writes != null) {
      appearance.appearanceWrites = Math.max(appearance.appearanceWrites ?? -1, writes);
      state.appearanceWrites = Math.max(state.appearanceWrites ?? -1, writes);
    }
  }

  async function commitAppearance(kind, result, generation = appearanceResetGeneration) {
    if (generation !== appearanceResetGeneration) return false;
    const floor = appearanceFloor();
    if ((result.archive_revision != null && result.archive_revision < floor)
      || (result.appearance_writes != null && result.appearance_writes < observedAppearanceWrites())) {
      // A later unrelated mutation may arrive before a create reply. A newer full library
      // or a deletion can establish that the new definition is already gone.
      const id = kind === 'create' && styleId(result.style);
      if (id && !appearance.deleted.has(id) && !appearance.definitions.has(id)
        && !((state.overview?.appearance_writes ?? -1) > (appearance.appearanceWrites ?? -1))
        && !(result.archive_revision < appearance.libraryRevision)) {
        appearance.definitions.set(id, result.style);
        appearance.definitionRevisions.set(id, result.archive_revision);
        repaintAppearance({ styleId: id });
        return true;
      }
      return false;
    }
    const includedWrite = result.changed === false ? 0 : 1;
    const previousWrites = state.appearanceWrites ?? state.overview?.appearance_writes ?? 0;
    appearance.needsSync ||= result.appearance_writes > previousWrites + includedWrite;
    const change = {};
    if (kind === 'card') {
      change.cardId = result.card_id;
      const ids = (result.style_ids || []).filter((id) => !appearance.deleted.has(id));
      appearance.cardBindings.set(result.card_id, ids);
      if (state.card && state.card.card_id === result.card_id) state.card.style_ids = [...ids];
    } else if (kind === 'tree') {
      change.treeId = result.tree_id;
      appearance.treeBindings.set(result.tree_id, appearance.deleted.has(result.style_id) ? null : result.style_id ?? null);
    } else if (kind === 'delete') {
      const id = change.styleId = result.style_id;
      appearance.deleted.add(id);
      appearance.definitions.delete(id);
      appearance.definitionRevisions.delete(id);
      sealTemplates.delete(id);
      for (const [cardId, ids] of appearance.cardBindings) {
        if (ids.includes(id)) appearance.cardBindings.set(cardId, ids.filter((styleId) => styleId !== id));
      }
      for (const [treeId, styleId] of appearance.treeBindings) {
        if (styleId === id) appearance.treeBindings.set(treeId, null);
      }
    } else {
      const id = change.styleId = result.style.style_id;
      if (appearance.deleted.has(id)) return false;
      rememberStyle(result.style, result.archive_revision, id);
    }
    takeAppearanceStamp(result);
    if (result.content_revision != null && state.contentRevision != null && result.content_revision !== state.contentRevision) {
      await refresh();
    } else {
      repaintAppearance(change);
    }
    if (appearance.needsSync && generation === appearanceResetGeneration) await syncAppearanceBindings().catch(() => {});
    return true;
  }

  async function writeAppearance(kind, path, body) {
    const generation = appearanceResetGeneration;
    const result = await api(path, body);
    requireCoherent(generation === appearanceResetGeneration);
    await commitAppearance(kind, result, generation);
    return result;
  }

  let appearanceBindingFlight;
  function syncAppearanceBindings() {
    if (PORTABLE) return Promise.resolve(false);
    const generation = appearanceResetGeneration;
    if (appearanceBindingFlight?.generation === generation) return appearanceBindingFlight.promise;
    const flight = { generation };
    appearanceBindingFlight = flight;
    flight.promise = api('styles?bindings=1').then((result) => takeAppearanceBindings(result, generation))
      .finally(() => { if (appearanceBindingFlight === flight) appearanceBindingFlight = null; });
    return flight.promise;
  }

  function takeAppearanceBindings(result, generation) {
    if (generation !== appearanceResetGeneration || !result?.styles || !result.card_styles || !result.tree_styles
      || archiveResetMoved(result)
      || (result.appearance_writes != null && result.appearance_writes < observedAppearanceWrites())) return false;
    if (!replaceStyles(new Map(Object.entries(result.styles)), result.archive_revision, { bindings: true })) return false;
    appearance.cardBindings = new Map(Object.entries(result.card_styles));
    appearance.treeBindings = new Map(Object.entries(result.tree_styles));
    appearance.needsSync = false;
    appearance.bindingsComplete = true;
    appearance.bindingResetGen = result.reset_gen ?? state.resetGen;
    takeAppearanceStamp(result);
    if (state.card?.card_id) state.card.style_ids = effectiveStyleIds(state.card);
    repaintAppearance({ all: true });
    return true;
  }

  async function openStylePicker({ tree, treeId, workspace, selected, path, target, card }) {
    if (PORTABLE || !WORKSPACES[workspace]) return;
    await styleLibrary(workspace);
    const generation = appearanceResetGeneration;
    const library = () => [...appearance.definitions.values()].filter((style) => style.workspace === workspace)
      .sort((a, b) => a.name.localeCompare(b.name));
    const boundIds = () => new Set(effectiveStyleIds(card));
    let pending = 0;
    const title = tree ? 'Tree appearance' : 'Style Card';
    const options = h('ul', { class: 'zt-style-options' });
    const filter = h('input', {
      type: 'search', placeholder: 'Search styles', 'aria-label': 'Search styles',
      autocomplete: 'off', style: 'width:100%;margin:6px 0 8px', oninput: draw,
    });
    const message = h('p', { class: 'msg err', role: 'status', hidden: true });
    const cancel = h('button', { class: 'btn', type: 'button', text: 'Close', onclick: () => close() });
    const add = h('button', { class: 'btn', type: 'button', text: '+ New style…', onclick: () => edit(), dataset: { styleEdit: '' } });
    const dialog = h('div', {
      class: tree ? 'zt-tree-appearance' : 'zt-style-picker', role: 'dialog', 'aria-modal': 'true', 'aria-label': title,
    }, h('div', { class: 'dlg-head' }, h('h3', { text: title }), cancel), filter, message, options, add);
    const close = openStyleDialog(dialog, filter);
    draw();

    async function runTreeWrite(id) {
      if (dialog.hasAttribute('aria-busy')) return;
      dialog.setAttribute('aria-busy', 'true');
      message.hidden = true;
      filter.disabled = true;
      dialog.querySelectorAll('button').forEach((button) => { button.disabled = true; });
      try {
        await enqueueAppearance(async () => {
          requireCoherent(generation === appearanceResetGeneration);
          await writeAppearance('tree', path, { ...target, style_id: id });
        });
        close();
      } catch (error) {
        message.textContent = error.message;
        message.hidden = false;
        if (error.status === 409) {
          await syncAppearanceBindings().catch(() => {});
          if (dialog.isConnected) draw();
        }
      } finally {
        dialog.removeAttribute('aria-busy');
        filter.disabled = false;
        dialog.querySelectorAll('button').forEach((button) => { button.disabled = false; });
        if (dialog.isConnected && !dialog.contains(document.activeElement)) filter.focus();
      }
    }

    async function applyCardStyle(style, surface) {
      const id = styleId(style);
      const route = surface ? 'card/surface' : boundIds().has(id) ? 'card/styles/remove' : 'card/styles/add';
      await writeAppearance('card', route, { ...target, style_id: id });
    }

    function updateCardChoices() {
      const bound = boundIds();
      const styles = library();
      const surfaceId = styleId(styles.find((style) => style.svg == null && bound.has(styleId(style))));
      const radios = [...options.querySelectorAll('[role="radio"]')];
      const tabStop = radios.find((button) => button.dataset.boundStyle === surfaceId) ?? radios[0];
      for (const button of options.querySelectorAll('[data-bound-style]')) {
        const id = button.dataset.boundStyle || null;
        const radio = button.getAttribute('role') === 'radio';
        const checked = radio ? id === surfaceId : bound.has(id);
        button.setAttribute(radio ? 'aria-checked' : 'aria-pressed', String(checked));
        if (radio) button.tabIndex = button === tabStop ? 0 : -1;
        $('.zt-style-mark', button).textContent = checked ? (radio ? '●' : '✓') : '';
      }
    }

    function updateStyleEditButtons() {
      dialog.querySelectorAll('[data-style-edit]').forEach((button) => { button.disabled = pending > 0; });
    }

    function enqueue(change) {
      pending++;
      updateStyleEditButtons();
      enqueueAppearance(async () => {
        requireCoherent(generation === appearanceResetGeneration);
        message.hidden = true;
        const before = library();
        try { await change(); }
        catch (error) {
          if (error.status !== 409) throw error;
          if (dialog.isConnected) {
            message.textContent = error.message;
            message.hidden = false;
          } else fail(error);
          await syncAppearanceBindings().catch(() => {});
        }
        finally {
          if (dialog.isConnected) {
            const styles = library();
            if (styles.length !== before.length || styles.some((style, index) => style !== before[index])) draw();
            else updateCardChoices();
          }
        }
      }).catch((error) => {
        if (dialog.isConnected) {
          message.textContent = error.message;
          message.hidden = false;
        } else fail(error);
      }).finally(() => {
        pending--;
        if (dialog.isConnected) updateStyleEditButtons();
      });
    }

    function edit(style) {
      openStyleEditor(workspace, style, draw);
    }

    function draw() {
      const styles = library();
      const treeChoice = effectiveTreeStyleId(treeId, selected);
      const search = filter.value.trim().toLocaleLowerCase();
      const active = document.activeElement;
      const focusKey = active?.dataset.styleFocus;
      const matches = (style) => style.name.toLocaleLowerCase().includes(search);
      const starterStyle = (preset) => library().find((style) => style.name.toLowerCase() === preset.name.toLowerCase());
      const matchingStyles = styles.filter(matches);

      function swatch(style) {
        const sample = h('span', { class: 'zt-style-swatch', 'aria-hidden': 'true' });
        if (hexColor(style?.fill)) sample.style.setProperty('--zt-fill', style.fill);
        if (hexColor(style?.edge)) sample.style.setProperty('--zt-edge', style.edge);
        return sample;
      }

      function row(style, surface = false) {
        const id = styleId(style);
        const label = style?.name ?? (tree ? 'Automatic palette' : 'Plain (no surface)');
        const stateAttrs = surface ? { role: 'radio' } : tree ? { 'aria-pressed': String(id === treeChoice) } : {};
        return h('li', { class: 'zt-style-row' },
          h('button', {
            class: 'zt-style-option', type: 'button', 'aria-label': label, ...stateAttrs,
            dataset: { styleFocus: `choice:${id ?? ''}`, styleName: style?.name, boundStyle: tree ? null : id ?? '' },
            onclick: () => tree ? runTreeWrite(id) : enqueue(() => applyCardStyle(style, surface)),
          }, tree ? swatch(style) : h('span', { class: 'zt-style-mark', 'aria-hidden': 'true' }),
          style?.svg ? styleSeal(style, tree ? 'zt-seal' : 'zt-seal zt-card-seal') : surface ? swatch(style) : null,
          h('span', { text: label })),
          style ? h('button', {
            class: 'mini-btn', type: 'button', text: 'Edit…', 'aria-label': `Edit ${label}`,
            dataset: { styleEdit: '', styleFocus: `edit:${id}` }, onclick: () => edit(style),
          }) : null);
      }

      function section(label, presets, surface) {
        const rows = matchingStyles.filter((style) => (style.svg == null) === surface).map((style) => row(style, surface));
        if (surface) rows.unshift(row(null, true));
        const starters = presets.filter((preset) => matches(preset) && !starterStyle(preset));
        return h('li', { class: 'zt-style-section' }, h('h4', { text: label }),
          h('ul', { class: 'zt-style-options', 'aria-label': label, role: surface ? 'radiogroup' : null,
            onkeydown: surface ? moveSurfaceChoice : null }, rows),
          starters.length ? h('div', { class: 'zt-style-presets', 'aria-label': surface ? 'Starter surfaces' : 'Starter icons' },
            starters.map((preset) => h('button', {
              type: 'button', title: `Create and apply ${preset.name}`, 'aria-label': `Create and apply ${preset.name}`,
              dataset: { styleFocus: `starter:${preset.name}` },
              onclick: () => enqueue(async () => {
                let style = starterStyle(preset);
                if (!style) {
                  const result = await writeAppearance('create', 'styles/create', { workspace, ...preset });
                  style = result.style;
                  requireCoherent(generation === appearanceResetGeneration);
                }
                if ((style.svg == null) !== surface) throw new Error(`A style named “${preset.name}” already exists.`);
                // Repeated clicks on a starter apply the same new definition.
                if (surface || !boundIds().has(styleId(style))) await applyCardStyle(style, surface);
              }),
            }, surface ? swatch(preset) : appearanceIcon(preset), h('span', { text: preset.name })))) : null);
      }

      options.replaceChildren(...(tree ? [row(null), ...matchingStyles.map((style) => row(style))]
        : [section('Icons & Seals', STARTER_ICONS, false), section('Card Surface', STARTER_SURFACES, true)]));
      if (search && !matchingStyles.length && (tree || !options.querySelector('.zt-style-presets'))) {
        options.append(h('li', { class: 'empty-hint', text: 'No matching styles' }));
      }
      if (!tree) updateCardChoices();
      updateStyleEditButtons();
      if (focusKey && !active.isConnected) {
        const control = options.querySelector(`[data-style-focus="${CSS.escape(focusKey)}"]`)
          ?? (focusKey.startsWith('starter:') ? options.querySelector(`[data-style-name="${CSS.escape(focusKey.slice(8))}"]`) : null);
        (control ?? filter).focus({ preventScroll: true });
      }
    }

    function moveSurfaceChoice(event) {
      const choices = [...event.currentTarget.querySelectorAll('[role="radio"]')];
      const index = choices.indexOf(event.target);
      const direction = { ArrowUp: -1, ArrowLeft: -1, ArrowDown: 1, ArrowRight: 1 }[event.key];
      if (index === -1 || direction === undefined) return;
      event.preventDefault();
      const next = choices[(index + direction + choices.length) % choices.length];
      next.focus();
      next.click();
    }
  }

  function openStyleEditor(workspace, style, onChange) {
    const generation = appearanceResetGeneration;
    const id = styleId(style);
    const title = id ? 'Edit style' : 'New style';
    const name = h('input', { type: 'text', required: true, autocomplete: 'off' });
    name.value = style?.name ?? '';
    const icon = h('textarea', { rows: 4, spellcheck: 'false', placeholder: '<svg viewBox="0 0 24 24">…</svg>' });
    icon.value = style?.svg ?? '';
    const upload = h('input', { type: 'file', accept: '.svg,image/svg+xml', 'aria-label': 'Upload an SVG icon' });
    const message = h('span', { class: 'msg', role: 'status' });
    const previewNote = h('div', { role: 'status' });
    const previews = ['Light', 'Dark'].map((label) => h('div', { class: 'zt-style-preview', dataset: { theme: label.toLowerCase() } }));
    let iconEdit = 0;
    const clearButton = (label, clear) => h('button', { class: 'mini-btn', type: 'button', text: 'Clear', 'aria-label': label, onclick: clear });

    function colorField(key) {
      const text = h('input', { type: 'text', placeholder: '#rrggbb', size: 8, maxlength: 7, spellcheck: 'false' });
      text.value = style?.[key] ?? '';
      const picker = h('input', { type: 'color' });
      picker.value = hexColor(text.value) ?? '#000000';
      text.addEventListener('input', () => {
        const hex = hexColor(text.value);
        if (hex) picker.value = hex;
        draw();
      });
      picker.addEventListener('input', () => { text.value = picker.value; draw(); });
      const clear = clearButton(null, () => { text.value = ''; picker.value = '#000000'; draw(); });
      const caption = h('div');
      const setLabel = (label) => {
        caption.textContent = label;
        text.setAttribute('aria-label', label);
        picker.setAttribute('aria-label', `Pick ${label.toLowerCase()}`);
        clear.setAttribute('aria-label', `Clear ${label.toLowerCase()}`);
      };
      return { text, setLabel, element: h('div', {}, caption,
        h('div', { class: 'zt-style-color' }, text, picker, clear)) };
    }

    const fill = colorField('fill');
    const edge = colorField('edge');
    const setIcon = (value) => { iconEdit++; icon.value = value; upload.value = ''; draw(); };
    upload.addEventListener('change', async () => {
      const file = upload.files[0];
      if (!file) return;
      const edit = ++iconEdit;
      try {
        if (file.size > 16 * 1024) throw new Error('The SVG file exceeds 16 KiB.');
        const text = await file.text();
        if (edit === iconEdit && dialog.isConnected) setIcon(text);
      } catch (error) {
        if (edit === iconEdit && dialog.isConnected) showError(error);
      }
    });
    icon.addEventListener('input', () => { iconEdit++; draw(); });
    name.addEventListener('input', draw);
    const presets = h('div', { class: 'zt-style-presets', 'aria-label': 'Starter icons' }, STARTER_ICONS.map((preset) =>
      h('button', { type: 'button', title: preset.name, 'aria-label': `Use ${preset.name} icon`, onclick: () => setIcon(preset.svg) },
        appearanceIcon(preset))));
    const form = h('form', { onsubmit: (event) => { event.preventDefault(); save(); }, novalidate: true },
      h('div', { class: 'dlg-head' }, h('h3', { text: title })),
      h('div', { class: 'zt-style-fields' },
        h('label', {}, 'Name', name),
        h('div', { class: 'zt-style-colors' }, fill.element, edge.element),
        h('label', {}, 'Small SVG', icon),
        h('div', { class: 'zt-style-color' }, upload, clearButton('Clear SVG icon', () => setIcon(''))),
        presets, previewNote, h('div', { class: 'zt-style-previews' }, previews)),
      h('div', { class: 'dlg-foot', style: 'flex-wrap:wrap' }, message,
        id ? h('button', { class: 'btn danger', type: 'button', text: 'Delete style', onclick: removeStyle }) : null,
        h('button', { class: 'btn', type: 'button', text: 'Cancel', onclick: () => close() }),
        h('button', { class: 'btn primary', type: 'submit', text: 'Save style' })));
    const dialog = h('div', { class: 'sheet-dlg zt-style-editor', role: 'dialog', 'aria-modal': 'true', 'aria-label': title }, form);
    const close = openStyleDialog(dialog, name);
    draw();

    function draw() {
      const draft = {
        name: name.value.trim() || 'Card title', fill: hexColor(fill.text.value.trim()), edge: hexColor(edge.text.value.trim()),
        svg: icon.value.trim() || null,
      };
      fill.setLabel(draft.svg ? 'Seal body' : 'Face tint');
      edge.setLabel(draft.svg ? 'Seal rim & icon' : 'Right bar');
      const validIcon = buildSafeSvg(draft.svg);
      previewNote.textContent = draft.svg && !validIcon ? 'No icon preview. Use a small SVG with currentColor or none for paint.' : '';
      for (const [index, preview] of previews.entries()) {
        preview.replaceChildren(h('small', { text: index === 0 ? 'Light' : 'Dark' }), h('div', { class: 't', text: draft.name }));
        applyCardAppearance(preview, cardAppearance({
          style_ids: draft.svg && !validIcon ? [] : ['__preview__'],
          styles: { __preview__: { style_id: '__preview__', ...draft } },
        }), true);
      }
    }

    function showError(error) {
      message.classList.add('err');
      if (error.code === 'surface_style_conflict') {
        const examples = Array.isArray(error.examples) ? error.examples.map((example) => {
          if (typeof example === 'string') return example;
          const name = example?.conflicting_style?.name ?? example?.conflicting_style;
          return example?.address && `${example.address}${typeof name === 'string' ? ` (${name})` : ''}`;
        }).filter(Boolean) : [];
        const count = Number.isInteger(error.count) ? `${error.count} affected Card${error.count === 1 ? '' : 's'}.` : '';
        message.textContent = [error.message, count, ...examples].filter(Boolean).join('\n');
      } else message.textContent = error.message;
    }

    async function write(change) {
      if (dialog.hasAttribute('aria-busy')) return;
      dialog.setAttribute('aria-busy', 'true');
      message.textContent = '';
      const fields = [...form.querySelectorAll('button, input, textarea')];
      for (const field of fields) field.disabled = true;
      try {
        if (await enqueueAppearance(() => {
          requireCoherent(generation === appearanceResetGeneration);
          return change();
        }) === false) return;
        close();
        await onChange();
      } catch (error) {
        if (dialog.isConnected) showError(error);
        else fail(error);
        if (error.status === 409) {
          await syncAppearanceBindings().catch(() => {});
          if (dialog.isConnected) draw();
          await onChange();
        }
      } finally {
        dialog.removeAttribute('aria-busy');
        for (const field of fields) field.disabled = false;
        if (dialog.isConnected && !dialog.contains(document.activeElement)) name.focus();
      }
    }

    function save() {
      const label = name.value.trim().normalize('NFC');
      if (!label || [...label].length > 64) { showError(new Error('Enter a name with 1–64 characters.')); name.focus(); return; }
      for (const field of [fill.text, edge.text]) {
        if (field.value.trim() && !hexColor(field.value.trim())) {
          showError(new Error('Enter a hex color in #rrggbb format or clear the field.'));
          field.focus();
          return;
        }
      }
      const draft = { name: label, fill: hexColor(fill.text.value.trim()), edge: hexColor(edge.text.value.trim()), svg: icon.value.trim() || null };
      if (!draft.fill && !draft.edge && !draft.svg) { showError(new Error('Set a fill color, edge color, or small SVG.')); return; }
      write(() => id ? writeAppearance('update', 'styles/update', { style_id: id, ...draft })
        : writeAppearance('create', 'styles/create', { workspace, ...draft }));
    }

    function removeStyle() {
      write(async () => {
        const current = (await styleLibrary(workspace)).find((item) => styleId(item) === id);
        if (!current) throw new Error('This style was already deleted.');
        const { card_count: cards, tree_count: trees } = current;
        if (cards + trees > 0 && !window.confirm(`Used by ${cards} cards and ${trees} trees. Delete “${current.name}” and clear those assignments?`)) return false;
        return writeAppearance('delete', 'styles/delete', { style_id: id });
      });
    }
  }

  /** Type-to-confirm, exactly like the CLI's `type ... to confirm` prompt. */
  function confirmPlan(title, lines, expected, { simple = false } = {}) {
    return new Promise((resolve) => {
      const input = h('input', { autocomplete: 'off', spellcheck: 'false', 'aria-label': 'Confirmation' });
      const ok = h('button', { class: 'btn primary' + (simple ? ' danger-fill' : ''), disabled: !simple, text: simple ? 'Delete' : 'Confirm' });
      const cancel = h('button', { class: 'btn', text: 'Cancel' });
      input.addEventListener('input', () => { ok.disabled = input.value.trim() !== expected; });
      input.addEventListener('keydown', (event) => {
        if (event.key === 'Enter' && !ok.disabled) ok.click();
        if (event.key === 'Escape') cancel.click();
      });
      const close = openOverlay(h('div', { class: 'sheet-dlg narrow', role: 'dialog' },
        h('div', { class: 'dlg-head' }, h('h3', { text: title })),
        h('div', { class: 'confirm-body' },
          h('pre', { text: lines.join('\n') }),
          simple ? null : h('p', {}, 'Type ', h('code', { text: expected }), ' to confirm:'),
          simple ? null : input,
        ),
        h('div', { class: 'dlg-foot' }, h('span', { class: 'msg' }), cancel, ok),
      ));
      ok.addEventListener('click', () => { close(); resolve(true); });
      cancel.addEventListener('click', () => { close(); resolve(false); });
      if (simple) {
        ok.addEventListener('keydown', (event) => { if (event.key === 'Escape') cancel.click(); });
        cancel.focus();
      } else input.focus();
    });
  }

  /**
   * The New subtree (or New Connection tree) dialog: a title and an optional purpose, then Create.
   * Nothing is written before Create; while the write is on its way the dialog stays open and busy,
   * so a second click cannot make a second tree (GUI-05). Answers the write's answer, or null.
   */
  function newTreeDialog(parent, workspace, create) {
    return new Promise((resolve) => {
      const kind = parent ? 'subtree' : 'Connection tree';
      const title = h('input', { autocomplete: 'off', spellcheck: 'false', placeholder: 'untitled', 'aria-label': 'Title' });
      const purpose = h('input', { autocomplete: 'off', spellcheck: 'false', placeholder: 'optional', 'aria-label': 'Purpose' });
      const ok = h('button', { class: 'btn primary', text: 'Create' });
      const cancel = h('button', { class: 'btn', text: 'Cancel' });
      const msg = h('span', { class: 'msg' });
      const dialog = h('div', { class: 'sheet-dlg narrow', role: 'dialog', 'aria-modal': 'true' },
        h('div', { class: 'dlg-head' }, h('h3', { text: parent ? `New subtree of ${parent.key}` : 'New Connection tree' })),
        h('div', { class: 'confirm-body field new-tree' },
          h('label', {}, h('span', { text: 'Title' }), title),
          h('label', {}, h('span', { text: 'Purpose' }), purpose),
          h('p', { class: 'hint', text: `The ${kind} starts with its root only, in the ${wsLabel(workspace)} workspace; mount Cards into it afterwards.` })),
        h('div', { class: 'dlg-foot' }, msg, cancel, ok));
      const close = openOverlay(dialog);
      let busy = false;
      const finish = (value) => { close(); resolve(value); };
      ok.addEventListener('click', async () => {
        if (busy) return;
        busy = true;
        dialog.setAttribute('aria-busy', 'true');
        for (const field of [title, purpose, ok, cancel]) field.disabled = true;
        ok.textContent = 'Creating…';
        msg.textContent = '';
        try {
          finish(await create({ title: title.value.trim(), purpose: purpose.value.trim() }));
        } catch (error) {
          busy = false;
          dialog.removeAttribute('aria-busy');
          for (const field of [title, purpose, ok, cancel]) field.disabled = false;
          ok.textContent = 'Create';
          msg.textContent = error?.message || String(error);
          title.focus();
        }
      });
      cancel.addEventListener('click', () => { if (!busy) finish(null); });
      dialog.addEventListener('keydown', (event) => {
        if (event.key === 'Enter') { event.preventDefault(); ok.click(); }
        if (event.key === 'Escape') { event.preventDefault(); event.stopPropagation(); cancel.click(); }
      });
      title.focus();
    });
  }

  function promptValue(title, label, initial) {
    return new Promise((resolve) => {
      const input = h('input', { value: initial || '', autocomplete: 'off', spellcheck: 'false' });
      const ok = h('button', { class: 'btn primary', text: 'Continue' });
      const cancel = h('button', { class: 'btn', text: 'Cancel' });
      const close = openOverlay(h('div', { class: 'sheet-dlg narrow', role: 'dialog' },
        h('div', { class: 'dlg-head' }, h('h3', { text: title })),
        h('div', { class: 'confirm-body field' }, h('p', { text: label }), input),
        h('div', { class: 'dlg-foot' }, h('span', { class: 'msg' }), cancel, ok),
      ));
      input.addEventListener('keydown', (event) => {
        if (event.key === 'Enter') ok.click();
        if (event.key === 'Escape') cancel.click();
      });
      ok.addEventListener('click', () => { close(); resolve(input.value.trim()); });
      cancel.addEventListener('click', () => { close(); resolve(null); });
      input.focus();
      input.select();
    });
  }

  /**
   * A list sheet (Broken links, Workspaces, Spreads, Commands). It is a modal dialog named by its
   * heading (S29, #171): focus moves into it and Tab stays inside while it lies open, Escape or a
   * route change (another Card in the hash, Back) closes it, and focus returns to what opened it.
   */
  let listDialogs = 0;
  function listDialog(title, rows) {
    const opener = document.activeElement;
    const id = `list-dlg-${++listDialogs}`;
    let shut = null;
    const close = () => {
      if (!shut) return;
      shut();
      shut = null;
      window.removeEventListener('hashchange', close);
      if (opener && opener.isConnected && typeof opener.focus === 'function') opener.focus();
    };
    const content = typeof rows === 'function' ? rows(() => close()) : rows;
    const dialog = h('div', { class: 'sheet-dlg narrow', role: 'dialog', 'aria-modal': 'true', 'aria-labelledby': id, tabindex: '-1' },
      h('div', { class: 'dlg-head' }, h('h3', { id, text: title })),
      h('div', { class: 'confirm-body' }, content),
      h('div', { class: 'dlg-foot' }, h('span', { class: 'msg' }), h('button', { class: 'btn primary', text: 'Close', onclick: () => close() })),
    );
    dialog.addEventListener('keydown', (event) => {
      if (event.key === 'Escape') { event.preventDefault(); event.stopPropagation(); close(); return; }
      if (event.key !== 'Tab') return;
      const stops = [...dialog.querySelectorAll('button, [href], input, select, textarea, summary, [tabindex]:not([tabindex="-1"])')]
        .filter((node) => !node.disabled && node.offsetParent !== null);
      if (!stops.length) { event.preventDefault(); return; }
      const first = stops[0];
      const last = stops[stops.length - 1];
      if (event.shiftKey && (document.activeElement === first || document.activeElement === dialog)) { event.preventDefault(); last.focus(); }
      else if (!event.shiftKey && document.activeElement === last) { event.preventDefault(); first.focus(); }
    });
    shut = openOverlay(dialog);
    window.addEventListener('hashchange', close);
    (dialog.querySelector('.confirm-body button, .confirm-body [href]') || dialog.querySelector('.dlg-foot .btn') || dialog).focus();
  }

  function showWorkspaces() {
    const summaries = state.overview?.workspaces || [];
    listDialog('Workspaces', (close) => [
      h('div', { class: 'ws-list' }, Object.keys(WORKSPACES).map((id) => {
        const summary = summaries.find((item) => item.id === id) || { topic_trees: 0, literature_trees: 0, cards: 0 };
        return h('button', {
          class: 'ws-row ' + id + (state.workspace === id ? ' on' : ''),
          onclick: () => { close(); setWorkspace(id, { toRoot: true }); },
        },
          h('span', { class: 'ws-tag ' + id, text: wsLabel(id) }),
          h('span', { class: 't', text: `${summary.topic_trees} Topic trees · ${summary.literature_trees} Literature trees · ${summary.cards} cards` }),
          h('span', { class: 'x', text: WORKSPACES[id].mcp }),
        );
      })),
      h('p', { class: 'hint', text: 'Links may cross workspaces; cards and trees never move between them.' }),
    ]);
  }

  async function showBroken() {
    const { broken } = await api('broken');
    listDialog(`Broken links · ${broken.length}`, (close) => (broken.length
      ? h('div', { class: 'chips' }, broken.map((item) => h('button', {
        class: 'chip broken', title: item.line,
        onclick: () => { close(); go(item.source); },
      }, h('span', { class: 'addr', text: item.source }), h('span', { class: 't', text: `${item.title} → ${item.target}` }),
      brokenTermFact(item) ? h('span', { class: 'term-fact', text: brokenTermFact(item) }) : null)))
      : h('p', { text: 'no broken links' })));
  }

  /** The term fact of a broken Term use: its authored word and why it is broken; none for an ordinary Link (S11, #153). */
  function brokenTermFact(item) {
    if (item.label == null) return '';
    return `“${item.label}” · ${item.reason === 'not_head' ? 'not a Term head' : 'missing'}`;
  }

  // ------------------------------------------------------------ tree locks
  // S01 (#124): the owner freezes a whole tree, edits a Lock's note, and unlocks it here and only
  // here. Every action is two steps: the route answers a plan, the owner reviews it and types the
  // confirmation word, and the confirmed request sends the plan's `plan_hash` back. The server
  // recomputes the plan under the edit lock; a stale hash answers the renewed plan and writes
  // nothing. Cancel sends nothing. The pure rules are `ZtLock` (`lock.js`).

  /** Read every Lock and the integrity result, then repaint the cabinet's lock button and the fault pill. */
  const emptyLockIntegrity = { ok: true, faults: [], latched: [] };
  function effectiveLocks() {
    return state.locks || { locks: state.activeLocks, integrity: state.lockIntegrity || emptyLockIntegrity };
  }

  let locksGeneration = 0;
  let lockFlight;
  function loadLocks() {
    if (state.locks) return Promise.resolve(state.locks);
    return lockFlight ??= (async () => {
      for (let attempt = 0; attempt < 2; attempt++) {
        const generation = locksGeneration;
        const summary = await api('locks?summary=1');
        if (generation !== locksGeneration) continue;
        state.locks = summary;
        paintLocks();
        if (state.overview) renderRail();
        return summary;
      }
      throw new Error('The Locks changed while loading. Reopen the panel to read the latest Locks.');
    })().finally(() => { lockFlight = null; });
  }

  /** The cabinet's Locks button counts the active Locks; one page-level pill names integrity faults. */
  function paintLocks() {
    const locks = effectiveLocks();
    const read = ZtLock.panel(locks);
    const open = $('#locks-open');
    open.textContent = read.active.length ? `Locks · ${read.active.length}` : 'Locks';
    const pill = $('#lock-pill');
    const line = ZtLock.faultLine(locks);
    pill.hidden = !line;
    pill.textContent = line || '';
    bands.take(locks);
  }

  /** The seal stamp: the first 12 characters of the digest, struck through when a fault was found. */
  function sealStamp(seal, broken) {
    return h('span', {
      class: 'lock-seal' + (broken ? ' broken' : ''),
      title: (broken ? 'Integrity fault: the tree no longer matches this seal. ' : '') + `Full seal: ${seal}`,
    }, h('span', { class: 'lbl', text: broken ? 'seal broken' : 'seal' }), h('span', { class: 'v', text: ZtLock.sealShort(seal) }));
  }

  /** The full digest, folded: it is evidence, not something to read every time. */
  function digestFold(seal) {
    return h('details', { class: 'lock-fold' },
      h('summary', { text: 'Full seal (SHA-256)' }),
      h('code', { class: 'lock-digest', text: seal || '' }));
  }

  /** A folded list: the summary counts it, the rows show only when opened. */
  function lockFold(label, rows, extra) {
    if (!rows.length) return null;
    return h('details', { class: 'lock-fold' + (extra ? ' ' + extra : '') },
      h('summary', { text: `${label} · ${rows.length}` }),
      h('ul', { class: 'lock-list' }, rows));
  }

  const pinRows = (groups) => groups.map((pin) => h('li', {},
    h('span', { class: 'a', text: pin.target }), h('span', { class: 'arrow', text: '←' }),
    h('span', { class: 'b', text: pin.sources.join(', ') })));

  /**
   * The Broken Links a plan or a Lock's retained `lock` event names (`ZtLock.warningsFold`), as one
   * folded warning list, every row kept (S04, #127). `null` when there are none.
   */
  function warningFold(fold) {
    if (!fold) return null;
    return h('details', { class: 'lock-fold warn' },
      h('summary', { text: fold.label }),
      h('ul', { class: 'lock-list' }, fold.rows.map((warning) => h('li', {},
        h('span', { class: 'a', text: warning.source }), h('span', { class: 'arrow', text: '→' }),
        h('span', { class: 'b broken', text: `${warning.target} (missing)` })))));
  }

  const dateOf = (at) => String(at || '').replace('T', ' ').replace(/:\d\d(\.\d+)?Z$/, ' UTC');

  /**
   * The tree as an index card in the dialog: what the owner freezes. Its address stamp sits in the
   * corner, the seal beside the count, and the rest folds away below.
   */
  /** The role of a locked tree's root: a handle is a Connection tree, a number a Topic, else Literature. */
  function lockKind(root, card) {
    const role = CONN.roleOf(CONN.treeOf(root));
    if (role === 'connection') return 'connection';
    return card && card.kind ? card.kind : role;
  }

  function lockCardView({ root, title, kind, workspace, count, pins, seal, broken, note, since, lockId, until, noteless }) {
    return h('div', { class: 'lock-card' + (kind === 'literature' ? ' literature' : kind === 'connection' ? ' connection' : ' topic') },
      h('div', { class: 'lock-card-head' },
        h('span', { class: 'kind-tag ' + (kind || ''), text: `${TREE_KIND_LABEL[kind] || 'Topic'} tree` }),
        h('span', { class: 'ws-tag ' + workspace, text: wsLabel(workspace) }),
        h('span', { class: 'lock-addr', text: root })),
      h('div', { class: 'lock-card-body' },
        // An untitled Connection root is titled with its own handle: it reads as untitled.
        title === root && CONN.roleOf(CONN.treeOf(root)) === 'connection'
          ? h('div', { class: 'lock-title untitled', text: '(untitled)' })
          : h('div', { class: 'lock-title' }, titleNodes(title || root)),
        h('div', { class: 'lock-facts' },
          h('span', { class: 'lock-count' }, h('b', { text: String(count) }), ` card${count === 1 ? '' : 's'}`),
          h('span', { class: 'lock-sub', text: `${pins} pinned target${pins === 1 ? '' : 's'}` }),
          // S06 (#129): a relock is a new promise, so the card names which Lock it shows.
          lockId != null ? h('span', { class: 'lock-sub', text: `lock ${lockId}` }) : null,
          since ? h('span', { class: 'lock-sub', text: `locked ${dateOf(since)}` }) : null,
          // S04 (#127): an ended Lock is the same card, dated at both ends.
          until ? h('span', { class: 'lock-sub', text: `unlocked ${dateOf(until)}` }) : null,
          sealStamp(seal, broken)),
        note ? h('p', { class: 'lock-note-text', text: note })
          : noteless ? h('p', { class: 'lock-note-text lock-note-empty', text: 'no note' }) : null));
  }

  /**
   * The two-step dialog every Lock action shares. `body(note)` builds the route's request; the
   * plan is fetched on open, again on "Review again" after the note changed, and replaced by the
   * renewed plan a stale confirmation answers. The note field and the typed word are never cleared
   * by a refusal. Resolves with the committed answer (`lock`, and `log_error` when the after-commit
   * `zt.log` mirror failed, S04 #127), or `null` on Cancel (nothing is sent).
   */
  function lockDialog({ action, path, heading, verb, body, note: initialNote, noteField, view }) {
    return new Promise((resolve) => {
      let plan = null;
      let busy = false;
      let closed = false;
      const summary = h('div', { class: 'lock-plan' }, h('p', { class: 'hint', text: 'Reading the plan…' }));
      const note = noteField ? h('textarea', {
        class: 'lock-note', rows: '3', spellcheck: 'false', 'aria-label': 'Lock note',
        placeholder: 'Why this tree is frozen (optional, at most 500 characters)',
      }) : null;
      if (note) note.value = initialNote || '';
      const counter = h('span', { class: 'lock-counter' });
      const review = h('button', { class: 'btn', type: 'button', text: 'Review again', hidden: true });
      const input = h('input', { autocomplete: 'off', spellcheck: 'false', 'aria-label': 'Confirmation' });
      const ok = h('button', { class: 'btn primary' + (action === 'unlock' ? ' danger-fill' : ''), type: 'button', disabled: true, text: verb });
      const cancel = h('button', { class: 'btn', type: 'button', text: 'Cancel' });
      const msg = h('span', { class: 'msg' });
      const setMsg = (text, kind) => { msg.textContent = text || ''; msg.className = 'msg' + (kind ? ' ' + kind : ''); };
      const dialog = h('div', { class: 'sheet-dlg narrow lock-dlg', role: 'dialog', 'aria-label': heading },
        h('div', { class: 'dlg-head' }, h('h3', { text: heading })),
        h('div', { class: 'confirm-body lock-body' },
          summary,
          note ? h('label', { class: 'lock-note-field' },
            h('span', { class: 'lock-note-label' }, h('span', { text: action === 'note' ? 'New note' : 'Note' }), counter),
            note) : null,
          h('div', { class: 'lock-confirm' },
            h('p', {}, 'Type ', h('code', { text: action }), ` to ${verb.toLowerCase()}:`),
            input),
        ),
        h('div', { class: 'dlg-foot' }, msg, review, cancel, ok),
      );
      const close = openOverlay(dialog);
      const noteValue = () => (note ? note.value : null);
      const sync = () => {
        if (closed) return;
        const checked = ZtLock.noteCheck(noteValue());
        if (note) {
          counter.textContent = `${checked.count} / ${ZtLock.NOTE_LIMIT}`;
          counter.classList.toggle('over', !checked.ok);
        }
        const fresh = ZtLock.planCurrent(plan, action, noteValue());
        dialog.classList.toggle('stale', !!plan && !fresh);
        review.hidden = !plan || fresh || !checked.ok;
        ok.disabled = busy || !fresh || input.value.trim() !== action;
      };
      const show = (answer) => {
        plan = answer.plan;
        // replaceChildren would print a folded-away `null` as text, so empty folds are dropped.
        summary.replaceChildren(...view(plan, answer.lines || []).filter(Boolean));
      };
      const fetchPlan = async () => {
        const checked = ZtLock.noteCheck(noteValue());
        if (!checked.ok) { setMsg(checked.error, 'err'); sync(); return; }
        busy = true;
        sync();
        try {
          show(await api(path, body(noteValue())));
          setMsg('');
        } catch (error) {
          setMsg(error.message, 'err');
        } finally { busy = false; sync(); }
      };
      const finish = (done) => { closed = true; close(); resolve(done); };
      ok.addEventListener('click', async () => {
        if (ok.disabled) return;
        busy = true;
        sync();
        try {
          const answer = await api(path, { ...body(noteValue()), confirm: action, plan_hash: plan.plan_hash });
          if (ZtLock.answer(answer) === 'applied') { finish(answer); return; }
          // The tree, the Lock or the archive moved since this plan: nothing was written. The
          // renewed plan replaces the old one; the note stays as typed and the owner reviews again.
          show(answer);
          input.value = '';
          setMsg('The plan changed since you read it, so nothing was written. Review the new plan and confirm again.', 'err');
        } catch (error) {
          setMsg(error.message, 'err');
        } finally { busy = false; sync(); }
      });
      cancel.addEventListener('click', () => finish(null));
      review.addEventListener('click', () => fetchPlan());
      input.addEventListener('input', sync);
      if (note) {
        note.addEventListener('input', () => {
          sync();
          if (plan && !ZtLock.planCurrent(plan, action, noteValue())) {
            const checked = ZtLock.noteCheck(noteValue());
            setMsg(checked.ok ? 'The note changed: review the plan again before you confirm.' : checked.error, 'err');
          } else setMsg('');
        });
      }
      dialog.addEventListener('keydown', (event) => {
        if (event.key === 'Escape') { event.preventDefault(); cancel.click(); }
        if (event.key === 'Enter' && event.target === input) { event.preventDefault(); ok.click(); }
      });
      sync();
      fetchPlan().then(() => { if (!closed) (note || input).focus(); });
    });
  }

  /** The Lock plan: the tree card, then what the promise covers, folded by degree of interest. */
  function lockPlanView(plan) {
    const regular = plan.regular_count;
    // A Connection tree's or a Topic's Lock also pins every mounted Card that lives outside it
    // (`coordinates.pins`): the dialog names them beside the pins of its Links.
    const mounts = (plan.coordinates && plan.coordinates.pins) || [];
    return [
      lockCardView({
        root: plan.root, title: plan.title, kind: lockKind(plan.root, { kind: plan.zone }), workspace: plan.workspace,
        count: plan.member_count, pins: new Set([...ZtLock.pinGroups(plan).map((g) => g.target), ...mounts.map((m) => m.target_address)]).size, seal: plan.seal,
      }),
      h('p', { class: 'lock-what', text: `Freezes the root and ${regular} regular card${regular === 1 ? '' : 's'}: no edit, move, insert, delete or new card in this tree, for you as for agents, until you unlock it here. Its pinned targets keep their addresses.` }),
      h('p', { class: 'lock-limit', text: 'Pins keep a target\'s address and existence only: its meaning, and any external document, artifact or cache availability, stay outside the seal promise.' }),
      digestFold(plan.seal),
      lockFold('Pinned targets', pinRows(ZtLock.pinGroups(plan))),
      lockFold('Pinned mounts', mounts.map((pin) => h('li', {},
        h('span', { class: 'a', text: pin.target_address }),
        h('span', { class: 'b', text: 'mounted here: it cannot be deleted or moved while this Lock lasts' })))),
      warningFold(ZtLock.warningsFold(plan.warnings, 'plan')),
      lockFold('Members', plan.members.map((member) => h('li', {},
        h('span', { class: 'a', text: member.address }),
        h('span', { class: 'b fp', title: member.fingerprint, text: String(member.fingerprint).slice(0, 12) })))),
    ];
  }

  /** An existing Lock's plan (unlock or note): the same tree card, built from the Lock's facts. */
  function existingLockView(plan, extra) {
    const card = state.byAddress.get(plan.root);
    // A latched fault breaks the seal exactly as a current one does (S06, #129).
    const broken = Boolean(ZtLock.panel(effectiveLocks()).broken[plan.lock_id]);
    return [
      lockCardView({
        root: plan.root, title: card ? card.title : plan.root, kind: lockKind(plan.root, card),
        workspace: plan.workspace, count: plan.member_count, pins: plan.pin_count, seal: plan.seal, broken,
        note: plan.previous_note, since: plan.locked_at, lockId: plan.lock_id,
      }),
      ...extra,
      digestFold(plan.seal),
    ];
  }

  /**
   * After a committed Lock action, the normal refresh (S05, #128, R222): it reads the overview,
   * its active seals and the selected Card again, so the cabinet's drawer, the desk's stack band and every open
   * copy of the tree's Cards show the new state. An open writing desk keeps its draft: a refresh
   * repaints the page under the dialogs and never closes one. A committed answer whose `zt.log`
   * mirror failed adds one separate warning line (`ZtLock.logWarning`, S04 #127, R105): the action
   * stays committed, so the first line still says what was done.
   */
  async function afterLock(message, answer) {
    toast(message);
    const warning = ZtLock.logWarning(answer);
    if (warning) toast(warning, 'warn');
    await refresh().catch(fail);
  }

  /** Lock tree: review the whole tree's plan, then freeze it. */
  /** Write one tree as a portable folder, and say where it went: nothing else shows that it happened. */
  async function exportTree(tree) {
    if (notInPortable('Exporting a tree')) return;
    const waiting = toast(`Exporting ${tree}…`);
    let written;
    try {
      written = await api('export', { tree });
    } finally {
      waiting.remove();
    }
    toast(`Exported ${written.cards} cards of ${written.tree} to ${written.folder}`, null, {
      label: 'Copy path',
      run: () => navigator.clipboard?.writeText(written.folder).then(() => toast('copied the folder path'), () => {}),
    });
  }

  async function lockTree(rootAddress) {
    if (notInPortable('Tree Locks')) return;
    const done = await lockDialog({
      action: 'lock', path: 'lock', verb: 'Lock tree', noteField: true, note: '',
      heading: `Lock tree ${rootAddress}`,
      body: (note) => ({ root: rootAddress, note: ZtLock.noteCheck(note).note }),
      view: (plan) => lockPlanView(plan),
    });
    const lock = done && done.lock;
    if (lock) await afterLock(`locked ${lock.root} · seal ${ZtLock.sealShort(lock.seal)}`, done);
    return lock || null;
  }

  /** Unlock tree: review exactly this Lock's release, then end it. */
  async function unlockTree(lock) {
    const done = await lockDialog({
      action: 'unlock', path: 'unlock', verb: 'Unlock tree',
      heading: `Unlock tree ${lock.root}`,
      body: () => ({ lock_id: lock.lock_id, tree: lock.root }),
      view: (plan) => existingLockView(plan, [
        h('p', { class: 'lock-what', text: `Ends lock ${plan.lock_id} only. Its ${plan.member_count} cards can be edited, moved and deleted again, the tree takes new cards, and its ${plan.pin_count} pinned target${plan.pin_count === 1 ? '' : 's'} are released unless another Lock pins them. The history stays in the archive.` }),
      ]),
    });
    const ended = done && done.lock;
    if (ended) await afterLock(`unlocked ${ended.root}`, done);
    return ended || null;
  }

  /** Edit lock note: a note change has its own confirmation and never reseals the tree. */
  async function editLockNote(lock) {
    const done = await lockDialog({
      action: 'note', path: 'lock/note', verb: 'Change note', noteField: true, note: lock.note || '',
      heading: `Lock note on ${lock.root}`,
      body: (note) => ({ lock_id: lock.lock_id, tree: lock.root, note: ZtLock.noteCheck(note).note }),
      view: (plan) => existingLockView(plan, [
        h('p', { class: 'lock-what', text: 'Changes only the note. The members, the pins and the seal stay as they are.' }),
      ]),
    });
    const noted = done && done.lock;
    if (noted) await afterLock(`note changed on ${noted.root}`, done);
    return noted || null;
  }

  /**
   * The lock panel: every active Lock as a card with its seal, faults and actions, and the ended
   * Locks folded below. Opening it is an integrity check point (the server records new faults).
   * A fault is shown beside its Lock; it hides nothing and never updates the shown seal.
   */
  async function lockPanel(focusRoot) {
    if (notInPortable('Tree Locks')) return;
    const body = h('div', { class: 'confirm-body lock-panel-body' }, h('p', { class: 'hint', text: 'Reading the locks…' }));
    const status = h('span', { class: 'lock-status' });
    let close = null;
    close = openOverlay(h('div', { class: 'sheet-dlg lock-panel', role: 'dialog', 'aria-label': 'Tree locks' },
      h('div', { class: 'dlg-head' }, h('h3', { text: 'Tree locks' }), status),
      body,
      h('div', { class: 'dlg-foot' }, h('span', { class: 'msg' }), h('button', { class: 'btn primary', text: 'Close', onclick: () => close() })),
    ));
    const act = (fn) => () => fn().then((done) => { if (done) { state.locks = null; return paint(); } }).catch(fail);
    // S06 (#129): one row per fault, current or latched; a latch names when it was recorded and
    // recedes a step below a fault the last comparison still sees.
    const faultRows = (faults) => faults.map((fault) => {
      const said = ZtLock.faultText(fault);
      return h('li', { class: fault.current ? 'fault-now' : 'fault-latched', title: [fault.expected && `expected ${fault.expected}`, fault.actual && `found ${fault.actual}`].filter(Boolean).join(' · ') || null },
        h('span', { class: 'a', text: said.kind }),
        said.where ? h('span', { class: 'b', text: said.where }) : null,
        h('span', { class: 'fault-when', text: said.when }));
    });
    const history = (view) => lockFold('History', view.history.map((event) => h('li', { class: 'ev ' + event.action, text: event.text })), 'lock-scroll');
    // S04 (#127): every Lock, active or ended, is the same index card with the same folds — its
    // note, seal and full digest, its Broken-link warnings, its members, its pins grouped by
    // target with their source addresses, and its whole history — each list whole and scrolling
    // in place. An ended Lock reads the snapshot its `lock` event captured, names its root by the
    // captured address (never today's Card there, R104), recedes a step and offers no action.
    // Reading, the members, the pins and the whole history stay on a faulted Lock; the seal shown
    // is the one the owner reviewed (`lock.seal`), never one computed from damaged content.
    const entry = (lock, faults, broken) => {
      const view = ZtLock.entryView(lock, false);
      const card = view.ended ? null : state.byAddress.get(lock.root);
      const run = {
        open: () => { close(); go(lock.root); },
        note: act(() => editLockNote(lock)),
        unlock: act(() => unlockTree(lock)),
      };
      const actions = ZtLock.entryActions(lock, Boolean(card)).map((item) => h('button', {
        class: 'btn' + (item.danger ? ' danger' : ''), text: item.label, dataset: { act: item.id }, onclick: run[item.id],
      }));
      return h('section', { class: 'lock-entry' + (view.ended ? ' lock-ended' : '') + (broken ? ' faulted' : '') + (!view.ended && lock.root === focusRoot ? ' focus' : ''), dataset: { lock: String(lock.lock_id) } },
        lockCardView({
          root: lock.root, title: card ? card.title : view.ended ? lock.root : `${lock.root} (root missing)`, kind: lockKind(lock.root, card),
          workspace: lock.workspace, count: lock.member_count, pins: view.pins.length,
          seal: lock.seal, broken, note: lock.note, since: lock.locked_at, lockId: lock.lock_id,
          until: lock.unlocked_at, noteless: true,
        }),
        faults.length ? h('ul', { class: 'lock-list lock-faults' }, faultRows(faults)) : null,
        view.ended && view.faultsRecorded
          ? h('p', { class: 'lock-recorded', text: `${view.faultsRecorded} integrity fault${view.faultsRecorded === 1 ? '' : 's'} recorded` }) : null,
        actions.length ? h('div', { class: 'lock-entry-actions' }, actions) : null,
        digestFold(lock.seal),
        warningFold(view.warnings),
        lockFold('Members', view.members.map((member) => h('li', {},
          h('span', { class: 'a', text: member.address }),
          h('span', { class: 'b fp', title: member.fingerprint, text: member.fingerprint.slice(0, 12) }))), 'lock-scroll'),
        lockFold('Pinned targets', pinRows(view.pins), 'lock-scroll'),
        history(view),
      );
    };
    const historyRow = (lock) => {
      // Older responders may already include the full historical record in the summary.
      if (Array.isArray(lock.events)) return entry(lock, [], false);
      const detail = h('div', { class: 'lock-history-detail' });
      const row = h('details', { class: 'lock-fold' },
        h('summary', { text: lock.root + ' · unlocked ' + dateOf(lock.unlocked_at) }), detail);
      let loading = false, loaded = false;
      row.addEventListener('toggle', async () => {
        if (!row.open || loading || loaded) return;
        loading = true;
        const generation = archiveReadGeneration;
        detail.replaceChildren(h('p', { class: 'hint', text: 'Reading Lock…' }));
        try {
          const record = await api('locks?id=' + enc(lock.lock_id));
          if (!detail.isConnected || generation !== archiveReadGeneration) return;
          if (record.lock_id !== lock.lock_id) throw new Error('The Lock record is unavailable.');
          detail.replaceChildren(entry(record, [], false));
          loaded = true;
        } catch (error) {
          if (detail.isConnected && generation === archiveReadGeneration) {
            detail.replaceChildren(h('p', { class: 'msg err', text: error.message }));
          }
        } finally { loading = false; }
      });
      return row;
    };

    const historySection = (ended, nextId) => {
      if (!ended.length && nextId == null) return null;
      const summary = h('summary', { text: 'Ended locks · ' + ended.length });
      const list = h('div', { class: 'lock-ended-list' }, ended.map(historyRow));
      const status = h('p', { class: 'msg err', role: 'status', hidden: true });
      const seen = new Set(ended.map((lock) => lock.lock_id));
      const more = h('button', { class: 'btn', type: 'button', text: 'Load older locks', hidden: nextId == null,
        onclick: async () => {
          const cursor = nextId;
          if (cursor == null || more.disabled) return;
          more.disabled = true;
          status.hidden = true;
          const generation = archiveReadGeneration;
          try {
            const page = await api('locks?history_next_id=' + enc(cursor));
            if (!list.isConnected || generation !== archiveReadGeneration) return;
            const older = page.locks.filter((lock) => !seen.has(lock.lock_id));
            for (const lock of older) seen.add(lock.lock_id);
            list.prepend(...older.map(historyRow));
            summary.textContent = 'Ended locks · ' + seen.size;
            nextId = page.history_next_id === cursor ? null : page.history_next_id;
            more.hidden = nextId == null;
          } catch (error) {
            if (list.isConnected && generation === archiveReadGeneration) {
              status.hidden = false;
              status.textContent = error.message;
            }
          } finally { more.disabled = false; }
        },
      });
      return h('details', { class: 'lock-fold lock-history' }, summary, more, status, list);
    };

    async function paint() {
      let locks;
      try {
        locks = await loadLocks();
      } catch (error) {
        body.replaceChildren(h('p', { class: 'msg err', text: error.message }));
        return;
      }
      const read = ZtLock.panel(locks);
      const faultsOf = (lock) => read.faultsOf[lock.lock_id] || [];
      status.className = 'lock-status' + (read.ok ? ' ok' : ' bad');
      status.textContent = read.ok ? 'all intact' : ZtLock.faultLine(locks);
      body.replaceChildren(...[
        read.loose.length ? h('ul', { class: 'lock-list lock-faults' }, faultRows(read.loose)) : null,
        read.active.length
          ? read.active.map((lock) => entry(lock, faultsOf(lock), Boolean(read.broken[lock.lock_id])))
          : h('p', { class: 'hint', text: 'No tree is locked. Open a tree and choose Lock tree to freeze it.' }),
        historySection(read.ended, locks.history_next_id),
      ].flat().filter(Boolean));
      const focus = body.querySelector('.lock-entry.focus');
      if (focus) focus.scrollIntoView({ block: 'nearest' });
    }
    if (!lockFlight) state.locks = null;
    await paint();
  }

  /**
   * When a Locked tree's band moves (S05, #128). `paintLocks` hands every new Locks read to `take`;
   * a band that arrived with it is wrapped round the drawer or stack by motion the first time each
   * one is painted, and a released band slides off once. Any other repaint shows the band still.
   * The first read of the page sets the baseline, so nothing moves at boot.
   */
  const bands = {
    was: null,
    now: null,
    played: new Set(),
    painting: new Set(),
    frame: null,
    take(locks) {
      if (!locks) return;
      this.was = this.now;
      this.now = new Set(ZtLock.panel(locks).active.map((lock) => lock.root));
      this.played = new Set();
    },
    motion(where, root) {
      if (!this.was || !this.now) return null;
      const move = this.now.has(root) && !this.was.has(root) ? 'on' : !this.now.has(root) && this.was.has(root) ? 'off' : null;
      const key = `${where} ${root}`;
      if (!move || this.played.has(key)) return null;
      // A refresh may paint the rail twice before the screen shows it: the motion counts as played
      // only once a frame has been drawn, so the band that reaches the screen still moves.
      this.painting.add(key);
      this.frame = this.frame || requestAnimationFrame(() => {
        for (const done of this.painting) this.played.add(done);
        this.painting.clear();
        this.frame = null;
      });
      return move;
    },
  };

  /**
   * The paper band of a Locked tree: on the desk a band across the whole stack with `locked` and
   * the seal's 12 characters and a wax seal on the root's face; in the cabinet a strap across the
   * drawer's end (its count tab already says `locked`). A released band slides off, then goes.
   */
  function lockBand(where, tree, lock) {
    const motion = bands.motion(where, tree.root);
    // Without motion a released band has no slide to finish; it is simply gone.
    if (!tree.locked && (motion !== 'off' || reduceMotion())) return null;
    // `band-*` names only: `.drawer`, `.desk`, `.on` and `.off` are taken by the cabinet and desk.
    const band = h('span', { class: `lock-band band-${where}` + (motion ? ` band-${motion}` : ''), 'aria-hidden': where === 'drawer' ? 'true' : null },
      where === 'desk' ? [
        h('span', { class: 'lbl', text: 'locked' }),
        lock ? h('span', { class: 'v', text: `seal ${ZtLock.sealShort(lock.seal)}` }) : null,
      ] : null,
      h('span', { class: 'wax', 'aria-hidden': 'true' }));
    if (motion === 'off') {
      // A page that draws no frames (a hidden window) never ends the animation; the timer still
      // takes the released band away.
      band.addEventListener('animationend', () => band.remove());
      setTimeout(() => band.remove(), 600);
    }
    return band;
  }

  /**
   * One tree's cabinet menu (S05, #128): Open tree, then Lock tree…, or the active Lock's panel,
   * note and unlock — the same dialogs the root's lock line and the panel open. It opens on a
   * drawer or a desk stack by right-click, a long press, Shift+F10 or the menu key, beside the
   * pointer, in the history menu's paper; arrows walk it, Esc and a click elsewhere close it.
   */
  const TREE_KIND_LABEL = { topic: 'Topic', literature: 'Literature', connection: 'Connection' };
  const treeMenu = (() => {
    let menu = null;
    const close = () => { if (menu) menu.remove(); menu = null; };
    document.addEventListener('pointerdown', (event) => { if (menu && !menu.contains(event.target)) close(); }, true);
    window.addEventListener('blur', close);

    async function run(id, tree, x, y) {
      if (id === 'open') { if (tree.kind === 'connection') openConnTree(tree.root); else go(tree.root); openRail(false); return; }
      if (id === 'appearance') { await openTreeAppearance(tree); return; }
      if (id === 'purpose') {
        if (notInPortable('Editing a Connection tree') || !tree.can_edit_tree) return;
        const purpose = await promptValue(`Edit purpose of ${tree.root}`, 'Leave blank to clear the purpose.', tree.purpose);
        if (purpose === null) return;
        await connApi('edit_connection_tree', { tree: tree.tree_id ?? tree.root, purpose: purpose || null });
        await refresh();
        return;
      }
      if (id === 'delete') { await deleteTree(tree); return; }
      if (id === 'new-subtree') { const parent = parentTreeContext(); if (parent && !parent.isAttached && parent.hostId === tree.tree_id) await newConnectionTree(parent); return; }
      if (id === 'shelf') { open(tree, x, y, 'shelf'); return; }
      if (id.startsWith('shelf:')) { await setLiteratureType(tree.root, id.slice(6)); return; }
      if (id === 'export') { await exportTree(tree.root); return; }
      if (id === 'lock') { await lockTree(tree.root); return; }
      if (id === 'panel') { await lockPanel(tree.root); return; }
      // Note and unlock act on the exact active Lock, read fresh if the page has none in hand.
      const locks = state.locks || await loadLocks();
      const lock = ZtLock.activeLock(locks, tree.root);
      if (!lock) throw new Error(`tree ${tree.root} is not locked any more`);
      if (id === 'note') await editLockNote(lock);
      else if (id === 'unlock') await unlockTree(lock);
    }

    /** The rows of one view: the tree's actions, or (`shelf`) the four Literature types. */
    function actionsOf(tree, view, here = false) {
      const current = shelfOf(tree);
      if (view === 'shelf') {
        return ZtLayout.SHELVES.map((shelf) => ({ id: 'shelf:' + shelf.id, label: shelf.label, note: shelf.id === current.id ? 'here now' : null, current: shelf.id === current.id }));
      }
      const [first, ...lockRows] = ZtLock.treeActions(tree.root, tree.locked, effectiveLocks());
      // On the Map the menu acts on the tree in view: Open tree would open what is open already.
      const opener = here && first?.id === 'open' ? null : first;
      const parent = here && !PORTABLE ? parentTreeContext() : null;
      return [opener,
        ...(parent && !parent.isAttached && tree.tree_id === parent.hostId ? [{ id: 'new-subtree', label: 'New subtree…', note: attachmentReady(parent) ? 'title, then create' : 'loading…', disabled: !attachmentReady(parent) }] : []),
        { id: 'export', label: 'Export tree', note: 'a folder that reads by itself' },
        { id: 'appearance', label: 'Tree appearance…', disabled: !canStyleTree(tree) },
        ...(tree.kind === 'connection' && !PORTABLE ? [{ id: 'purpose', label: 'Edit purpose…', disabled: !tree.can_edit_tree }] : []),
        ...(tree.kind === 'literature' ? [{ id: 'shelf', label: 'Literature type', note: current.label }] : []), ...lockRows,
        { id: 'delete', label: 'Delete tree…', note: tree.locked ? 'unlock first' : 'review, then delete', danger: true, disabled: !!tree.locked }].filter(Boolean);
    }

    function open(tree, x, y, view = 'actions', above = false, { here = false, alignRight = false } = {}) {
      close();
      const rows = actionsOf(tree, view, here).map((item) => h('button', {
        class: 'nav-row' + (item.danger ? ' danger' : '') + (item.current ? ' current' : ''), role: 'menuitem', dataset: { act: item.id },
        disabled: item.disabled ? true : null, title: item.disabled ? item.note : null,
        onclick: () => { if (item.disabled) return; close(); run(item.id, tree, x, y).catch(fail); },
      }, h('span', { class: 't', text: item.label }), item.note ? h('span', { class: 'addr', text: item.note }) : null));
      menu = h('div', { class: 'nav-menu tree-menu', role: 'menu', 'aria-label': `Tree ${tree.root}` },
        h('div', { class: 'nav-menu-head', text: view === 'shelf'
          ? `Shelve ${tree.root} under`
          : `${TREE_KIND_LABEL[tree.kind] || 'Topic'} ${tree.root}${tree.locked ? ' · locked' : ''}` }),
        rows);
      menu.addEventListener('keydown', (event) => {
        const items = [...menu.querySelectorAll('.nav-row')];
        const at = items.indexOf(document.activeElement);
        if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
          // The menu's arrows walk the menu only, never the Map behind it.
          event.preventDefault();
          event.stopPropagation();
          items[(at + (event.key === 'ArrowDown' ? 1 : items.length - 1)) % items.length].focus();
        } else if (event.key === 'Escape' || event.key === 'Tab') {
          event.preventDefault();
          event.stopPropagation();
          close();
        }
      });
      document.body.append(menu);
      // Beside the pointer, kept inside the window.
      const box = menu.getBoundingClientRect();
      const left = alignRight ? x - box.width : x;
      menu.style.left = `${Math.round(Math.max(8, Math.min(left, innerWidth - box.width - 8)))}px`;
      const top = above ? y - box.height : y;
      menu.style.top = `${Math.round(Math.max(8, Math.min(top, innerHeight - box.height - 8)))}px`;
      (menu.querySelector('.nav-row.current') || menu.querySelector('.nav-row')).focus();
    }

    /** Give one drawer or stack its menu; answers the element. */
    function wire(el, tree) {
      let held = null;
      let opened = false;
      const at = () => { const box = el.getBoundingClientRect(); return [box.left + 14, box.bottom + 4]; };
      el.addEventListener('contextmenu', (event) => { event.preventDefault(); open(tree, event.clientX, event.clientY); });
      el.addEventListener('keydown', (event) => {
        if (event.key === 'ContextMenu' || (event.shiftKey && event.key === 'F10')) { event.preventDefault(); open(tree, ...at()); }
      });
      el.addEventListener('pointerdown', (event) => {
        if (event.button !== 0) return;
        opened = false;
        held = setTimeout(() => { opened = true; open(tree, ...at()); }, 500);
      });
      for (const name of ['pointerup', 'pointerleave', 'pointercancel']) el.addEventListener(name, () => clearTimeout(held));
      // A long press opened the menu: the click that ends it does not also open the tree.
      el.addEventListener('click', (event) => { if (opened) { opened = false; event.stopImmediatePropagation(); event.preventDefault(); } }, true);
      return el;
    }

    return { wire, close, open };
  })();

  /** The shelf a Literature tree stands on. */
  const shelfOf = (tree) => ZtLayout.shelves([tree])[0] || ZtLayout.SHELVES[ZtLayout.SHELVES.length - 1];

  /** The label stuck on a Literature root in the reader; it opens the four shelves beside itself. */
  function shelfTag(card) {
    const tree = { root: card.address, kind: 'literature', literature_type: card.literature_type };
    return h('button', {
      class: 'shelf-tag', 'aria-haspopup': 'menu', title: 'Literature type: click to shelve this book under another type',
      onclick: (event) => {
        const box = event.currentTarget.getBoundingClientRect();
        treeMenu.open(tree, box.left, box.bottom + 6, 'shelf');
      },
    }, h('span', { text: shelfOf(tree).label }), h('span', { class: 'caret', 'aria-hidden': 'true', text: '▾' }));
  }

  const SHELF_GLIDE_MS = 420;

  /** Where each drawer and stack sits now, so a change of shelf can glide them from there. */
  const shelvedBoxes = () => new Map([...document.querySelectorAll('[data-shelved]')]
    .map((el) => [el.dataset.shelved, el.getBoundingClientRect()]));

  /** Every drawer and stack glides from its old place to its new one: the same object, moved. */
  function glideShelved(before) {
    if (reduceMotion()) return;
    for (const el of document.querySelectorAll('[data-shelved]')) {
      const from = before.get(el.dataset.shelved);
      if (!from) continue;
      const to = el.getBoundingClientRect();
      const dx = from.left - to.left;
      const dy = from.top - to.top;
      if (!dx && !dy) continue;
      el.animate([{ transform: `translate(${dx}px, ${dy}px)` }, { transform: 'none' }], { duration: SHELF_GLIDE_MS, easing: 'cubic-bezier(.4, 0, .2, 1)' });
    }
  }

  /** Move one Literature tree to another shelf. No Card changes, so a Locked tree moves too. */
  async function setLiteratureType(root, literatureType) {
    const shelf = ZtLayout.SHELVES.find((item) => item.id === literatureType);
    if (!shelf) throw new Error(`unknown Literature type \`${literatureType}\`; expected ${ZtLayout.SHELVES.map((item) => item.id).join(', ')}`);
    const before = shelvedBoxes();
    const result = await api('literature/type', { at: root, literature_type: literatureType });
    if (!result.changed) return;
    // The book moves at once, and the full read waits for the glide: it redraws these elements.
    const tree = state.overview.trees.find((item) => item.root === root);
    if (tree) tree.literature_type = literatureType;
    if (state.card && state.card.address === root) {
      state.card.literature_type = literatureType;
      document.querySelector('.shelf-tag')?.replaceWith(shelfTag(state.card));
    }
    renderRail();
    if (!state.card) renderDesk();
    glideShelved(before);
    toast(`${root} is on the ${shelf.label} shelf`);
    await new Promise((settle) => setTimeout(settle, SHELF_GLIDE_MS));
    await refresh();
  }

  /** The tree root's lock line in the reader: its state in words, and the one action that fits it. */
  function lockLine(card) {
    const locks = effectiveLocks();
    const lock = ZtLock.activeLock(locks, card.address);
    if (!lock) {
      if (ZtLock.cardState(card)?.locked) {
        return h('div', { class: 'lock-line locked' },
          h('span', { class: 'lock-state', text: 'Locked tree' }),
          actionButton('Lock panel', null, () => lockPanel(card.address), { cls: 'lock-btn' }));
      }
      // Locking is a tree action: it lives in the Tree ▾ menu, so the card only states the tree's state.
      return h('div', { class: 'lock-line' },
        h('span', { class: 'lock-state', text: 'Unlocked tree', title: 'Lock the tree from Tree ▾ on the Map: review the whole tree, then freeze it' }));
    }
    const broken = Boolean(ZtLock.panel(locks).broken[lock.lock_id]);
    return h('div', { class: 'lock-line locked' },
      h('span', { class: 'lock-state', title: 'Edit, type, move, delete, insert and new cards wait for an unlock; reading, linking, the Table and Reply stay open',
        text: (lock.locked_at ? `Locked since ${dateOf(lock.locked_at)}` : 'Locked tree') + ' · writing waits for an unlock' }),
      sealStamp(lock.seal, broken),
      actionButton('Lock panel', null, () => lockPanel(card.address), { cls: 'lock-btn' }),
      actionButton('Unlock tree…', null, () => unlockTree(lock), { cls: 'lock-btn', danger: true }));
  }

  /**
   * A Card's own Lock facts under its actions, quiet (S03, #126): the Locked tree it belongs to and
   * since when, and the Locked trees that pin it. The server's `lock` and `pinned_by` come with the
   * Card itself, so they repaint with every refresh. A tree root's own Lock is its lock line above.
   */
  function cardLockLine(card) {
    const facts = ZtLock.cardState(card);
    if (!facts) return null;
    const member = facts.locked && !facts.root;
    if (!member && !facts.pinnedBy.length) return null;
    // A quiet link to one Card: the Locked root, or a source Card that holds a pinning Link.
    const quiet = (address) => h('button', { class: 'lock-open', text: address, title: `Open ${address}`, onclick: () => go(address) });
    // S05 (#128): the pinning Links' source Cards, from the Locks the page last read.
    const holders = facts.pinnedBy.length ? ZtLock.pinHolders(effectiveLocks(), card.address, facts.pinnedBy) : [];
    return h('div', { class: 'lock-line card-lock' },
      member ? h('span', { class: 'lock-state', title: facts.lockedWhy },
        'Locked with tree ', quiet(facts.tree),
        facts.since ? ` since ${dateOf(facts.since)}` : '',
        ' · writing waits for its unlock') : null,
      member ? actionButton('Lock panel', null, () => lockPanel(facts.tree), { cls: 'lock-btn', title: `Open the lock panel at tree ${facts.tree}; Unlock tree is there` }) : null,
      holders.length ? h('span', { class: 'lock-pinned', title: facts.pinnedWhy },
        `Pinned by locked ${holders.length === 1 ? 'tree' : 'trees'} `,
        holders.flatMap((holder, index) => [index ? '; ' : null, quiet(holder.tree),
          holder.sources.length ? [' via ', holder.sources.flatMap((source, at) => [at ? ', ' : null, quiet(source)])] : null]),
        ' · move, insert and delete wait; editing stays open') : null);
  }

  function showHelp() {
    const rows = COMMANDS.filter(([syntax, , scope]) => offered(syntax, scope));
    const on = (feature) => ZtFeatures.allows(state.features, feature);
    const keys = [': command', on('search') ? '/ or Ctrl+K search' : null, 'Alt+← Alt+→ back forward', 'g go',
      on('reply') ? 'n b e r m i' : 'n b e m i', 'Del delete', 'u up', '↑↓→ walk', 'c copy the address', 'v view', 'x unfold', 'p table',
      'P table with relations', 's study a mathematical unit (on the desk: ← → stations, Space turn over, 1 2 3 Learn Review Look up)',
      'w workspace', 'f fit', on('ask') ? 'ask the box, then y keeps the proposed Table and Esc cancels it' : null, 'Esc close'];
    listDialog('Commands', [
      h('p', { text: 'The command bar speaks the Session’s language:' }),
      h('pre', { text: rows.map(([syntax, desc]) => `${syntax.padEnd(30)} ${desc}`).join('\n') }),
      h('p', { text: 'Keys: ' + keys.filter(Boolean).join(' · ') }),
    ]);
  }

  // ---------------------------------------------------------------- figures
  function encodeCaption(caption) {
    const singleLine = caption.replace(/\r\n|[\r\n\t]/g, ' ');
    if (/\p{Cc}/u.test(singleLine)) throw new Error('An image caption cannot contain control characters');
    const normalized = singleLine.trim();
    if ([...normalized].length > 1024) throw new Error('An image caption may hold at most 1,024 characters');
    return normalized.replace(/&/g, '&amp;').replace(/\[/g, '&#91;').replace(/\]/g, '&#93;')
      .replace(/[\\*_<`]/g, (char) => '\\' + char);
  }

  const figureMarkdown = (caption, sha) => `![${encodeCaption(caption)}](artifact:${sha})`;

  async function uploadLocalImage(file) {
    if (file.size > 16 * 1024 * 1024) throw new Error('Images must be 16 MiB or smaller');
    const response = await fetch('/api/artifact/upload', {
      method: 'POST', headers: { 'X-ZT-Token': TOKEN, 'Content-Type': 'application/octet-stream' }, body: file,
    });
    const data = await response.json().catch((error) => { if (response.ok) throw error; return {}; });
    if (!response.ok) {
      const error = new Error(data.error || 'Upload failed');
      error.code = data.code;
      throw error;
    }
    return data;
  }

  function pickLocalImages({ multiple = true } = {}) {
    return new Promise((resolve) => {
      const input = h('input', {
        type: 'file', multiple, hidden: true, accept: 'image/png,image/jpeg,image/gif,image/webp,image/bmp,image/svg+xml',
      });
      const finish = (files) => { input.remove(); resolve(files); };
      input.addEventListener('change', () => finish([...input.files]), { once: true });
      input.addEventListener('cancel', () => finish([]), { once: true });
      document.body.append(input);
      input.click();
    });
  }

  let openEditorSession = null;

  /** One figure, large, over a dimmed desk: the only thing to look at. */
  function showFigure(sha, caption, figureCtx = null) {
    caption ??= '';
    const source = h('p', { class: 'figure-source' });
    const explanation = h('p', { class: 'figure-explanation' });
    const explained = (held) => { explanation.textContent = held?.explanation || (typeof held === 'string' ? held : ''); };
    if (PORTABLE) explained(PORTABLE.explanation(sha));
    const warning = h('p', { class: 'figure-msg err', role: 'status' });
    const msg = h('div', { class: 'figure-msg', role: 'status' });
    const editRow = h('div', { class: 'figure-edit-row' });
    const actions = h('div', { class: 'figure-actions' });
    const mutationActions = h('div', { class: 'figure-actions' });
    const gap = h('span', { class: 'zt-figure-gap', text: PORTABLE ? 'figure not in this export' : 'figure not in this archive' });
    const image = figureCtx?.missing ? null : h('img', { src: figureUrl(sha), alt: caption });
    image?.addEventListener('error', () => image.replaceWith(gap), { once: true });
    const button = (label, onclick, cls = '') => h('button', { class: `btn ${cls}`, type: 'button', text: label, onclick });
    const setMsg = (message, error = false) => {
      msg.textContent = message;
      msg.classList.toggle('err', error);
    };
    const closeBtn = button('Close', () => close());
    actions.append(button('Copy Markdown', async () => {
      try {
        const copied = await copyText(figureMarkdown(caption, sha));
        setMsg(copied ? 'Markdown copied' : 'Could not copy Markdown', !copied);
      } catch (error) { setMsg(error.message, true); }
    }), closeBtn);
    const dialog = h('div', { class: 'figure-view', role: 'dialog', 'aria-modal': 'true', 'aria-label': 'Figure', onclick: (event) => { if (event.target === event.currentTarget) close(); } },
      image || gap,
      caption ? h('p', { class: 'figure-caption' }, titleNodes(caption)) : null,
      explanation, source, warning, mutationActions, editRow, actions, msg,
    );
    const closeOverlay = openOverlay(dialog);
    closeBtn.focus({ preventScroll: true });
    const onKey = (event) => {
      if (event.key !== 'Escape' || layers.at(-1)?.firstElementChild !== dialog) return;
      event.preventDefault();
      event.stopImmediatePropagation();
      close();
    };
    function close() {
      document.removeEventListener('keydown', onKey, true);
      closeOverlay();
    }
    document.addEventListener('keydown', onKey, true);

    if (canEditFigure(figureCtx)) {
      const { card, cardId, coordId, fingerprint, imageIndex } = figureCtx;
      const desk = () => {
        const session = openEditorSession;
        if (!session || !session.isOpen()) return null;
        return (session.cardId ? session.cardId === cardId : session.address === card?.address) ? session : null;
      };
      const occurrence = { index: imageIndex, sha };
      const showDesk = () => {
        setMsg('');
        editRow.replaceChildren();
        mutationActions.replaceChildren(h('span', { class: 'figure-msg', text: 'This Card is open in the writing desk' }),
          button('Continue in writing desk', () => {
            const session = desk();
            if (!session) { paintActions(); return; }
            close();
            session.focusAndSelectOccurrence(imageIndex, sha, card);
          }));
      };
      let busy = false;
      const attempt = async (action, details = {}) => {
        if (busy) return;
        if (desk()) { showDesk(); return; }
        busy = true;
        const controls = [...mutationActions.querySelectorAll('button'), ...editRow.querySelectorAll('button, input')];
        for (const control of controls) control.disabled = true;
        setMsg(action === 'replace' ? '' : 'Saving figure…');
        let result;
        try {
          if (action === 'replace') {
            const [file] = await pickLocalImages({ multiple: false });
            if (!file || !dialog.isConnected) return;
            setMsg('Uploading image…');
            const uploaded = await uploadLocalImage(file);
            if (!dialog.isConnected) return;
            details = { replacement_sha256: uploaded.sha256 };
            setMsg('Saving figure…');
          }
          result = await api('card/image', {
            card_id: cardId, coord_id: coordId ?? undefined, base_fingerprint: fingerprint,
            image: { index: imageIndex, sha256: sha }, action, ...details,
          }, undefined, () => dialog.isConnected && !desk());
          if (!result && dialog.isConnected && desk()) showDesk();
        } catch (error) {
          const refused = ZtDraft.checkRefusal(error.check);
          setMsg(refused ? refused.headline : error.message, true);
          if (refused?.detail) msg.append(h('p', { text: refused.detail }));
          if (refused?.blocking.length) msg.append(h('ul', {}, refused.blocking.map((line) => h('li', { text: `${line.rule} ${line.message}` }))));
          if (error.code === 'legacy_links_in_image') {
            editRow.replaceChildren(button('Open in writing desk', () => {
              const session = desk();
              close();
              if (session) session.focusAndSelectOccurrence(imageIndex, sha, card);
              else editCardText(card, occurrence).catch(fail);
            }));
          }
        } finally {
          busy = false;
          for (const control of controls) control.disabled = false;
        }
        if (!result) return;
        close();
        // api() invalidates the archive reads, including Card text, before this refresh.
        for (const key of renderedCards.keys()) {
          if (JSON.parse(key)[0] === cardId) renderedCards.delete(key);
        }
        if (result.changed === false) {
          // Re-uploading the same bytes can repair the image without changing the Card revision.
          if (action === 'replace') figureReloads.set(sha, Date.now());
          if ((actionSubject().card ?? state.card)?.card_id === cardId) renderReader();
          return;
        }
        await refresh(undefined, { followRemoved: false }).catch(fail);
      };
      const cancel = () => { editRow.replaceChildren(); setMsg(''); };
      function paintActions() {
        if (desk()) { showDesk(); return; }
        mutationActions.replaceChildren(
          button('Edit caption', () => {
            setMsg('');
            const input = h('input', { type: 'text', value: caption, 'aria-label': 'Figure caption' });
            const saveCaption = () => attempt('caption', { caption: input.value });
            input.addEventListener('keydown', (event) => {
              if (event.key === 'Enter') { event.preventDefault(); saveCaption(); }
            });
            editRow.replaceChildren(input, button('Save', saveCaption, 'primary'), button('Cancel', cancel));
            input.focus();
            input.select();
          }),
          button('Replace image', () => attempt('replace')),
          button('Remove from Card', () => {
            setMsg('');
            editRow.replaceChildren(button('Confirm remove', () => attempt('remove'), 'danger'), button('Cancel', cancel));
            editRow.firstElementChild.focus();
          }));
      }
      paintActions();
    }

    if (PORTABLE) return;
    api('artifact?sha=' + enc(sha)).then((info) => {
      const from = info.source || {};
      if (info.status === 'corrupt') {
        warning.textContent = 'Image file is corrupt on disk — replace or remove it';
        gap.textContent = 'corrupt figure';
        if (image?.isConnected) image.replaceWith(gap);
      } else if (info.status === 'missing') {
        warning.textContent = 'Image file is not held in this archive — replace or remove it';
        if (image?.isConnected) image.replaceWith(gap);
      }
      if (from.file_id && from.path) {
        source.append('From Scholar Archive', from.work_id ? ` · Work ${from.work_id}` : '', ' · ',
          info.in_document
            ? h('a', { href: info.in_document, target: '_blank', rel: 'noopener noreferrer', text: 'open it in the book' })
            : from.path);
        fetch(`/scholar/explanation/${from.file_id}?path=${enc(from.path)}&sha=${enc(sha)}`)
          .then((answer) => (answer.ok ? answer.json() : null))
          .then((found) => explained(found && found.explanation))
          .catch(() => {});
      } else if (from.kind === 'local') source.textContent = 'Local image';
      else if (info.status === 'present') source.textContent = 'Stored image';
    }).catch(() => {});
  }

  /**
   * Choose a figure of a Scholar Archive Work and return its Markdown. The
   * search starts from the Literature tree being written in, so the likely
   * figures come first; everything else stays one search away.
   */
  function pickFigure(kind, card) {
    return new Promise((resolve) => {
      const tree = (card || state.card)?.address.split('/')[0] || '';
      const chooseDocument = kind === 'documents';
      const rootNode = state.overview?.trees.find((node) => node.tree === tree && node.kind === 'literature');
      const query = h('input', { type: 'search', placeholder: 'Search Works by title or author', autocomplete: 'off', spellcheck: 'false', value: rootNode ? rootNode.title || '' : '' });
      const works = h('div', { class: 'figure-works' });
      const figures = h('div', { class: 'figure-grid' }, h('p', { class: 'figure-hint', text: `Choose a Work to see its ${kind}.` }));
      const msg = h('span', { class: 'msg' });
      let done = false;
      const finish = (markdown) => { if (done) return; done = true; close(); resolve(markdown); };
      const close = openOverlay(h('div', { class: 'sheet-dlg figure-pick', role: 'dialog', onkeydown: (event) => {
        if (event.key === 'Escape') { event.preventDefault(); event.stopPropagation(); finish(null); }
      } },
        h('div', { class: 'dlg-head' }, h('h3', { text: chooseDocument ? 'Scholar Archive document' : 'Scholar Archive figure' })),
        h('div', { class: 'figure-pick-body' }, h('div', { class: 'figure-side' }, query, works), figures),
        h('div', { class: 'dlg-foot' }, msg, h('button', { class: 'btn', text: 'Cancel', onclick: () => finish(null) })),
      ));
      let searchTicket = 0;
      const search = debounce(async () => {
        const ticket = ++searchTicket;
        try {
          const found = await api('scholar/works?q=' + enc(query.value.trim()));
          if (ticket !== searchTicket) return;
          if (!found.works.length && query.value.trim() && rootNode && query.value === rootNode.title) {
            query.value = ''; search(); return;  // No exact title match: show every Work with documents.
          }
          works.replaceChildren(...(found.works.length ? found.works.map((work) => h('button', {
            class: 'figure-work', onclick: (event) => {
              for (const other of works.querySelectorAll('.on')) other.classList.remove('on');
              event.currentTarget.classList.add('on');
              openWork(work);
            },
          }, h('span', { class: 't', text: work.title || `Work ${work.work_id}` }), h('span', { class: 'y', text: [work.year, (work.authors || '').split(',')[0]].filter(Boolean).join(' · ') })))
            : [h('p', { class: 'figure-hint', text: 'No Work with Markdown documents matches.' })]));
          if (found.works.length === 1) works.querySelector('.figure-work').click();
        } catch (error) { msg.textContent = error.message; msg.className = 'msg err'; }
      }, 220);
      let workTicket = 0;
      async function openWork(work) {
        const ticket = ++workTicket;
        figures.replaceChildren(h('p', { class: 'figure-hint', text: `Reading ${kind}…` }));
        msg.textContent = '';
        msg.className = 'msg';
        try {
          if (chooseDocument) {
            const { files } = await api('scholar/files?work_id=' + work.work_id);
            if (ticket !== workTicket || done) return;
            figures.replaceChildren(files.length ? h('div', { class: 'figure-docs' },
              h('span', { class: 'figure-docs-label', text: 'Link a document' }),
              files.map((file) => h('button', {
                class: 'figure-doc', title: file.path, onclick: () => finish(file.markdown),
              }, h('span', { class: 'kind', text: file.kind === 'pdf' ? 'PDF' : file.bilingual ? 'MD 中英' : 'MD' }), h('span', { class: 'n', text: file.name }))))
              : h('p', { class: 'figure-hint', text: 'This Work has no documents available.' }));
            return;
          }
          const listing = await api('scholar/artifacts?work_id=' + work.work_id);
          if (ticket !== workTicket || done) return;
          const shown = listing.artifacts.filter((item) => item.shown && item.availability === 'present');
          const items = shown.length ? shown : listing.artifacts.filter((item) => item.availability === 'present');
          if (!items.length) { figures.replaceChildren(h('p', { class: 'figure-hint', text: 'This Work\'s Markdown shows no figures.' })); return; }
          figures.replaceChildren(...items.map((item) => {
            const frame = h('span', { class: 'figure-thumb' });
            const cell = h('button', { class: 'figure-cell', title: item.path, onclick: async () => {
              cell.disabled = true;
              try {
                const kept = await api('scholar/artifact', { file_id: item.file_id, path: item.path });
                finish(kept.markdown);
              } catch (error) { msg.textContent = error.message; msg.className = 'msg err'; cell.disabled = false; }
            } }, frame, h('span', { class: 'figure-cell-caption' }, h('b', { text: String(item.number) }), ' ', item.caption || 'no caption'));
            preview(item, frame, ticket);
            return cell;
          }));
          msg.textContent = `${items.length} figure${items.length === 1 ? '' : 's'} · choose one to show it in the Card`;
          msg.className = 'msg';
        } catch (error) {
          if (ticket === workTicket && !done) figures.replaceChildren(h('p', { class: 'figure-hint err', text: error.message }));
        }
      }
      // Thumbnails load one after another, so the first figures appear first.
      let queue = Promise.resolve();
      function preview(item, frame, ticket) {
        queue = queue.then(async () => {
          if (ticket !== workTicket || done) return;
          try {
            const shot = await api('scholar/preview', { file_id: item.file_id, path: item.path });
            frame.replaceChildren(h('img', { src: shot.data_url, alt: '' }));
          } catch { frame.textContent = '—'; }
        });
      }
      query.addEventListener('input', search);
      search();
      query.focus();
    });
  }

  // ----------------------------------------------------------- the editor
  const reverseLinksLine = /^[^\S\n]*<!-- zt:reverse-links -->[^\S\n]*$/m;

  function clampInsertionPoint(value, pos) {
    const marker = reverseLinksLine.exec(value);
    const max = marker ? Math.max(0, marker.index - 1) : value.length;
    const at = Math.max(0, Math.min(pos, max));
    const firstNewline = value.indexOf('\n');
    const firstLine = firstNewline < 0 ? value : value.slice(0, firstNewline);
    const hasTitleLine = /^#(?:[ \t]|$)/.test(firstLine);
    if (hasTitleLine && marker?.index !== 0 && (firstNewline < 0 || at <= firstNewline)) {
      return { at: Math.min(firstNewline < 0 ? value.length : firstNewline + 1, max), belowTitle: true };
    }
    return { at, belowTitle: false };
  }

  function hasImageFiles(transfer) {
    return Array.from(transfer?.types || []).includes('Files') && (!transfer.items?.length
      || Array.from(transfer.items).some((item) => item.kind === 'file' && item.type.startsWith('image/')));
  }

  // The rendered index distinguishes identical digests. If the source does not give a unique
  // correspondence, leave the author's selection alone instead of selecting another image.
  function draftFigureRange(card, value, index, sha) {
    if (!card?.html || card.text == null) return null;
    const saved = card.text.replace(/\r\n?/g, '\n');
    const body = saved.slice(0, reverseLinksLine.exec(saved)?.index ?? saved.length);
    const template = h('template', { html: card.html });
    const figures = [...template.content.querySelectorAll('.zt-figure')].filter((figure) => figure.dataset.artifact === sha);
    const ordinal = figures.findIndex((figure) => figure.dataset.imageIndex === String(index));
    if (ordinal < 0) return null;
    const labelKey = (label) => label.trim().replace(/\s+/g, ' ').toLowerCase();
    const refs = new Map();
    for (const ref of body.matchAll(/^ {0,3}\[([^\]\n]+)\]:[ \t]*(?:<artifact:([a-f0-9]{64})>|artifact:([a-f0-9]{64}))(?=\s|$)/gm)) {
      const key = labelKey(ref[1]);
      if (!refs.has(key)) refs.set(key, ref[2] || ref[3]);
    }
    const candidates = [];
    for (const match of body.matchAll(/(?<!\\)(?:\\\\)*!\[/g)) {
      const start = match.index + match[0].length - 2;
      let depth = 1;
      let end = start + 2;
      for (; depth && end < body.length; end++) {
        if (body[end] === '\\') end++;
        else if (body[end] === '[') depth++;
        else if (body[end] === ']') depth--;
      }
      if (depth) continue;
      const tail = body.slice(end);
      const inline = /^\(\s*(?:<artifact:([a-f0-9]{64})>|artifact:([a-f0-9]{64}))(?:\s+(?:"[^"\n]*"|'[^'\n]*'|\([^\n)]*\)))?\s*\)/.exec(tail);
      const ref = /^\[([^\]\n]*)\]/.exec(tail);
      const digest = inline ? inline[1] || inline[2] : refs.get(labelKey(ref?.[1] || body.slice(start + 2, end - 1)));
      if (digest === sha) candidates.push({ start, end: end + (inline?.[0].length ?? ref?.[0].length ?? 0) });
    }
    if (candidates.length !== figures.length) return null;
    const range = candidates[ordinal];
    if (value === saved || value.startsWith(saved.slice(0, range.end))) return range;
    if (!value.endsWith(saved.slice(range.start))) return null;
    const shift = value.length - saved.length;
    return { start: range.start + shift, end: range.end + shift };
  }

  /**
   * The writing desk: raw Markdown on the left, rendered on the right.
   * `save(text)` persists and returns the address to open afterwards.
   *
   * `hub` opens the desk as the composer of one agent Hub Card draft (S17, #118, design §9.6): the
   * type is Hub and the Workspace is the agent's whatever the cabinet shows, the placement
   * controls choose the Hub level and the Card the draft is filed under, and the hub precheck runs
   * with every edit, so Save is offered only for a draft that would pass it. `hub.chosen` holds
   * the placement the reader chose, for the caller's own Save.
   */
  function openEditor({ heading, initial, literature, bibtex, save, bibtexCheck, cardType, facet, emphasis, level, term,
    reply, hub, card, readonlyBody = false, onEditText, focusImage }) {
    if (notInPortable('The writing desk')) return Promise.resolve(null);
    return new Promise((resolve) => {
      let editGen = 0;
      // Regular Cards choose a Card type; Topic and Literature Cards are always ideas.
      // A Model Card is the entry point of its model, or one of its parts when it has a facet: any
      // short label, with the common facets offered as suggestions. A part may be core or aside.
      // A Term Card (S14, #161) carries a term name instead: none makes it a Term list.
      let chosenType = cardType;
      let chosenFacet = facet || '';
      let chosenEmphasis = emphasis || '';
      let chosenLevel = level || '';
      let chosenTerm = term || '';
      const facetInput = cardType ? h('input', {
        class: 'facet-input', 'aria-label': 'Model facet', list: 'zt-facets', maxlength: 32, spellcheck: 'false',
        placeholder: 'whole model', value: chosenFacet,
        title: 'Empty: the Model Card of a whole model. A label (设定, 均衡, a worked example…): a Model part, which belongs to the Model Card it is filed under and to every Model Card that imports it (its **引入** section)',
        oninput: (event) => { chosenFacet = event.target.value.trim(); dirty = true; emphasisPick.hidden = !chosenFacet; levelPick.hidden = !!chosenFacet; update(); },
      }) : null;
      const emphasisPick = cardType ? h('select', {
        class: 'emphasis-pick', 'aria-label': 'Emphasis', hidden: !chosenFacet,
        title: 'How much of a reader\'s attention this part asks for',
        onchange: (event) => { chosenEmphasis = event.target.value; dirty = true; update(); },
      },
        h('option', { value: '', text: 'regular' }),
        Object.entries(EMPHASIS).map(([id, info]) => h('option', { value: id, text: id, title: info.note })),
      ) : null;
      if (emphasisPick) emphasisPick.value = chosenEmphasis;
      // A whole model (no facet) carries its elaboration level instead of an emphasis.
      const levelPick = cardType ? h('select', {
        class: 'emphasis-pick level-pick', 'aria-label': 'Elaboration level', hidden: !!chosenFacet,
        title: 'How fully the model is elaborated: L1 concept (in words, no Derivation parts), L2 formal (self-sufficient, with Derivation parts) or L3 empirical (estimated from data)',
        onchange: (event) => { chosenLevel = event.target.value; dirty = true; update(); },
      },
        h('option', { value: '', text: 'no level' }),
        Object.entries(LEVELS).map(([id, info]) => h('option', { value: id, text: info.label, title: info.note })),
      ) : null;
      if (levelPick) levelPick.value = chosenLevel;
      const facetPick = cardType ? h('span', { class: 'facet-pick', hidden: cardType !== 'model' },
        h('span', { class: 'lbl', text: 'Part' }), facetInput, emphasisPick, levelPick,
        h('datalist', { id: 'zt-facets' }, Object.entries(FACETS).map(([id, info]) => h('option', { value: id, label: info.note }))),
      ) : null;
      // The term name sits beside the type stamps and shows only while Term is chosen, as the
      // facet does for Model: one line, at most 40 characters, no Link syntax. Empty: a Term list.
      const termInput = cardType ? h('input', {
        class: 'term-name', 'aria-label': 'Term name', maxlength: ZtDraft.TERM_NAME_MAX, spellcheck: 'false', autocomplete: 'off',
        placeholder: 'no name: a Term list', value: chosenTerm,
        title: 'The exact term this Card defines. Empty: the Card is a Term list, whose Side successors are its terms. Other Cards use a term with [[name@address]]',
        oninput: (event) => { chosenTerm = event.target.value; dirty = true; update(); },
      }) : null;
      const termPick = cardType ? h('span', { class: 'term-pick', hidden: cardType !== 'term' },
        h('span', { class: 'lbl', text: 'Name' }), termInput) : null;
      const typePick = cardType && !hub ? h('div', { class: 'type-pick', role: 'radiogroup', 'aria-label': 'Card type' },        h('span', { class: 'lbl', text: 'Type' }),
        Object.entries(CARD_TYPES).map(([id, info]) => h('button', {
          class: id + (id === cardType ? ' on' : ''), role: 'radio', 'aria-checked': id === cardType ? 'true' : 'false',
          title: `${info.label} Card — ${info.note}`, text: info.label, dataset: { type: id },
          onclick: (event) => {
            chosenType = id;
            dirty = dirty || id !== cardType;
            for (const button of event.currentTarget.parentNode.querySelectorAll('button')) {
              button.classList.toggle('on', button.dataset.type === id);
              button.setAttribute('aria-checked', button.dataset.type === id ? 'true' : 'false');
            }
            // Only the chosen type's own field shows: a facet for Model, a name for Term.
            facetPick.hidden = id !== 'model';
            termPick.hidden = id !== 'term';
            if (id === 'term') termInput.focus();
            update();
          },
        })),
        facetPick,
        termPick,
      ) : null;
      const text = h('textarea', { spellcheck: 'true', 'aria-label': 'Card Markdown' });
      text.value = initial;
      text.readOnly = readonlyBody;
      text.classList.toggle('readonly-body', readonlyBody);
      // Reply: the relation selector rewrites only the supplied prefix, never the reader's own
      // sentences, and the destination selector names the human Topic the reply is filed in.
      const replyBar = reply ? (() => {
        const { target, destinations, draft, kinds } = reply;
        const prefixOf = (index) => `${kinds[index][0]} [[${target.address}]]：`;
        const relationPick = h('select', {
          class: 'reply-kind', 'aria-label': 'Relation to the agent Card',
          title: 'The relation word supplied before the Link; your own sentences stay as you wrote them',
          onchange: (event) => {
            const index = Number(event.target.value);
            // The draft module owns the placement rule: replace the supplied prefix in place, or put
            // it back after the title when the reader removed it.
            text.value = ZtDraft.replySwapPrefix(text.value, prefixOf(draft.relation), prefixOf(index));
            editGen += 1;
            draft.relation = index;
            dirty = true;
            update();
          },
        }, kinds.map(([word, note], index) => h('option', { value: String(index), text: word, title: note })));
        // S05 (#128): a human Topic inside a Locked tree takes no reply. It stays listed, marked
        // `locked` and not choosable; when it is the Topic the reader chose last, it stays chosen and
        // the note says why, so the page never silently files the reply somewhere else.
        const paintDestination = () => {
          const locked = draft.destination ? ZtLock.destinationLock(draft.destination) : null;
          draft.note.textContent = locked ? locked.why : '';
          draft.note.className = 'reply-note' + (locked ? ' err dest-locked' : '');
          return locked;
        };
        const destinationPick = h('select', {
          class: 'reply-dest', 'aria-label': 'Destination Topic',
          title: 'The human Topic this reply is filed in: a side successor of its last card, or the first direct successor of an empty Topic',
          onchange: (event) => {
            draft.destinationIndex = Number(event.target.value);
            draft.destination = destinations[draft.destinationIndex] || null;
            if (!paintDestination()) setMsg(draft.destination ? `filed in ${draft.destination.title} (${draft.destination.address})` : `filed in a new Topic ${reply.fallback}`);
          },
        },
          destinations.map((topic, index) => {
            const locked = ZtLock.destinationLock(topic);
            return h('option', {
              value: String(index), disabled: Boolean(locked), title: locked ? locked.why : null,
              text: `${topic.title || '(untitled)'} · ${topic.address}${locked ? ' · locked' : ''}`,
            });
          }),
          h('option', { value: '-1', text: `new Topic ${reply.fallback}` }),
        );
        destinationPick.value = String(draft.destination ? Math.max(0, destinations.indexOf(draft.destination)) : -1);
        paintDestination();
        relationPick.value = String(draft.relation);
        return h('div', { class: 'reply-bar' },
          h('span', { class: 'lbl', text: `Reply to ${target.address}` }),
          relationPick,
          h('span', { class: 'lbl', text: 'in' }),
          destinationPick,
          draft.note,
        );
      })() : null;
      // S17 (#118, design §9.6): a Spread filed as a Hub Card fixes the type and the Workspace and
      // leaves the placement to these controls. A rewrite goes back to the one hub it was drafted
      // from and nowhere else; a new draft may be filed at any destination a create allows.
      const hubOptions = !hub ? [] : hub.destination && hub.destination.how === 'edit'
        ? [hub.destination]
        : (hub.choices || []).filter((choice) => choice.how === 'side');
      const hubLevels = [...new Set(hubOptions.map((choice) => choice.level))];
      const hubPlaced = hub ? {
        level: hub.destination ? hub.destination.level : (hubLevels[0] || ''),
        how: hub.destination ? hub.destination.how : 'side',
        at: hub.destination ? hub.destination.at : '',
        base: hub.destination ? hub.destination.base || null : null,
      } : null;
      if (hub) hub.chosen = hubPlaced;
      const hubDestinations = () => hubOptions.filter((choice) => choice.level === hubPlaced.level);
      const hubLevelPick = hub ? h('select', {
        class: 'hub-level', 'aria-label': 'Hub level',
        title: 'How wide the subject is: one line of thought, one Topic tree, or several Topic trees',
        onchange: (event) => {
          hubPlaced.level = event.target.value;
          const [first] = hubDestinations();
          hubPlaced.at = first ? first.at : '';
          hubPlaced.base = first && first.base ? first.base : null;
          fillDestinations();
          dirty = true;
          update();
        },
      }, hubLevels.map((level) => h('option', { value: level, text: level }))) : null;
      const hubDestPick = hub ? h('select', {
        class: 'hub-dest', 'aria-label': 'Destination of the hub draft',
        title: 'The Card the hub is filed under: a side successor of a Card of the agent Workspace',
        onchange: (event) => {
          if (event.target.value === '') {
            hubPlaced.at = '';
            hubPlaced.base = null;
          } else {
            const choice = hubDestinations()[Number(event.target.value)];
            hubPlaced.at = choice ? choice.at : '';
            hubPlaced.base = choice && choice.base ? choice.base : null;
          }
          dirty = true;
          update();
        },
      }) : null;
      const hubFaults = hub ? h('div', { class: 'hub-faults', 'aria-live': 'polite' }) : null;
      // `keepEmpty` starts the select on its "where is it filed?" placeholder, which is how a plan
      // with no destination — a missing register — asks the reader for one inside the editor.
      const fillDestinations = (keepEmpty = false) => {
        if (!hubDestPick) return;
        const options = hubDestinations();
        const placeholder = keepEmpty ? [h('option', { value: '', text: '— where is it filed? —' })] : [];
        let index = options.findIndex((choice) => choice.at === hubPlaced.at);
        if (index < 0 && !keepEmpty && options.length) {
          hubPlaced.at = options[0].at;
          hubPlaced.base = options[0].base || null;
          index = 0;
        }
        hubDestPick.replaceChildren(...placeholder, ...(options.length
          ? options.map((choice, at) => h('option', { value: String(at), text: `${choice.title || '(untitled)'} · ${choice.at}`, title: choice.note || '' }))
          : [h('option', { value: '', text: 'no destination at this level' })]));
        hubDestPick.value = index >= 0 ? String(index) : '';
      };
      // Only the hub draft has a placement: every other desk (Edit, a new Card, Insert, Reply) opens
      // with `hubPlaced` null and must not read it (S24, #120: reading it broke every other desk).
      if (hub) {
        hubLevelPick.value = hubPlaced.level;
        fillDestinations(!hubPlaced.at);
      }
      const hubBar = hub ? h('div', { class: 'hub-bar' },
        h('span', { class: 'lbl', text: 'Hub Card' }),
        h('span', { class: 'hub-ws', text: 'agent workspace', title: 'A filed Spread becomes an agent Workspace Hub Card, whatever Workspace the cabinet shows; filing a Spread itself creates no Card' }),
        h('span', { class: 'lbl', text: 'level' }), hubLevelPick,
        h('span', { class: 'lbl', text: 'under' }), hubDestPick,
        h('span', { class: 'hub-note', text: hub.note || '' }),
      ) : null;
      const bib = bibtex !== undefined
        ? h('textarea', { class: 'bib', spellcheck: 'false', 'aria-label': 'BibTeX', placeholder: '@book{Smith2024,\n  title = {Example Book}\n}' })
        : null;
      if (bib) bib.value = bibtex;
      const preview = h('div', { class: 'preview md' });
      const msg = h('span', { class: 'msg' });
      const saveBtn = h('button', { class: 'btn primary' }, 'Save', h('kbd', { text: 'Ctrl S' }));
      const cancelBtn = h('button', { class: 'btn', text: 'Cancel' });
      const completion = h('div', { class: 'command-menu', hidden: true });
      // S04 (#146): the correction slip of a save the Card check refused. It lies on the desk's
      // front edge, beside Save: the blocking lines first, each one finds its sentence in the draft
      // when clicked; the advice recedes under a fold. A new Save takes the slip away first.
      const deskCheck = h('div', { class: 'desk-check', hidden: true, 'aria-live': 'polite' });
      const findFault = (line, row) => {
        const fields = [text, bib].filter(Boolean);
        for (const field of fields) {
          const at = ZtDraft.locateFault(field.value, line);
          if (!at) continue;
          field.focus();
          field.setSelectionRange(at.start, at.end);
          // Bring the selected sentence into the textarea's view: its line, a little below the top.
          const lineHeight = parseFloat(getComputedStyle(field).lineHeight) || 20;
          const before = field.value.slice(0, at.start).split('\n').length - 1;
          field.scrollTop = Math.max(0, (before - 2) * lineHeight);
          row.classList.remove('unfound');
          return;
        }
        row.classList.add('unfound');
        row.title = 'this sentence is not in the draft as written (the check reads the plain text); find it by hand';
        text.focus();
      };
      const paintDeskCheck = (refused) => {
        if (!refused) { deskCheck.hidden = true; deskCheck.replaceChildren(); return; }
        const row = (line) => {
          const node = h('button', {
            class: 'desk-check-line' + (line.blocking ? ' blocking' : ' advice'), type: 'button',
            title: line.fault ? `${line.rule} ${line.fault} · click to find it in the draft` : 'click to find it in the draft',
            onclick: () => findFault(line, node),
          }, h('span', { class: 'rule', text: line.rule }), h('span', { class: 'line', text: line.text }));
          return node;
        };
        // The slip carries its own headline, so the desk's message line may change under it.
        deskCheck.replaceChildren(...[
          h('div', { class: 'desk-check-head', text: refused.incomplete ? 'Check not finished · nothing saved' : `Card check · nothing saved · ${refused.blocking.length} to fix` }),
          h('div', { class: 'desk-check-detail', text: refused.detail || 'Click a line to find it in the draft, fix it, then Save again.' }),
          ...refused.blocking.map(row),
          refused.advice.length
            ? h('details', { class: 'desk-check-advice' }, h('summary', { text: `+${refused.advice.length} advice` }), refused.advice.map(row))
            : null,
        ].filter(Boolean));
        deskCheck.hidden = false;
      };
      let bibTitle = null;
      let dirty = false;

      const setMsg = (message, kind) => { msg.textContent = message || ''; msg.className = 'msg' + (kind ? ' ' + kind : ''); };
      // S17: the last hub precheck answer. Its faults are painted under the Markdown pane and Save
      // waits for a draft that would pass, so a hub is never filed with a fault the report names.
      let hubCheck = null;
      let pendingUploads = 0;
      let saving = false;
      const uploadWaitMessage = 'Wait for image upload to finish before saving…';
      const syncSaveDisabled = () => {
        saveBtn.disabled = saving || pendingUploads > 0 || (hub && !hubCheck?.ok);
        menuButton.disabled = saving;
      };
      const paintHubCheck = () => {
        if (!hubFaults) return;
        const faults = (hubCheck && hubCheck.faults) || [];
        hubFaults.replaceChildren(...(faults.length
          ? faults.map((fault) => h('div', { class: 'hub-fault', dataset: { fault: fault.fault } },
            h('span', { class: 'f', text: fault.fault }), h('span', { class: 'd', text: fault.detail })))
          : [h('div', { class: 'hub-ok', text: hubCheck ? 'the hub precheck passes' : 'checking…' })]));
        syncSaveDisabled();
        if (faults.length) setMsg(`${faults.length} hub fault${faults.length === 1 ? '' : 's'} to fix before Save`, 'err');
      };
      const hubPrecheck = async () => {
        if (!hub) return;
        if (!hubPlaced.at) {
          hubCheck = {
            ok: false,
            faults: [{
              fault: 'destination',
              detail: !hubOptions.length
                ? 'the agent Workspace has no Card a hub can be filed under: create an agent Topic or publish the register first'
                : hub.missing === 'register'
                  ? 'the agent Workspace has no register, so a field hub has nowhere to hang; choose a destination for a topic or line hub'
                  : 'choose where the hub is filed',
            }],
          };
          paintHubCheck();
          return;
        }
        try {
          hubCheck = await hub.check(text.value, hubPlaced.level, hubPlaced.how, hubPlaced.at);
        } catch (error) {
          hubCheck = { ok: false, faults: [{ fault: 'destination', detail: error.message || String(error) }] };
        }
        paintHubCheck();
      };
      const update = debounce(async () => {
        try {
          if (bib) {
            if (bib.value.trim()) {
              try {
                const checked = await bibtexCheck(bib.value);
                bibTitle = checked.title;
                setMsg(checked.note || `Citation key ${checked.citation_key}`, checked.warn ? 'err' : 'ok');
              } catch (error) {
                bibTitle = null;
                setMsg(error.message, 'err');
              }
            } else { bibTitle = null; setMsg('Paste or type one BibTeX entry.'); }
          }
          const draftText = text.value;
          const rendered = await api('render', { text: draftText, literature: !!literature });
          if (!text.isConnected || text.value !== draftText) return;
          const title = literature ? (bibTitle ?? literature.title ?? '') : rendered.title;
          preview.innerHTML = rendered.html;
          preview.prepend(h('h1', { class: 'title' + (title ? '' : ' untitled') }, title ? titleNodes(title) : 'Untitled — start with “# Title”'));
          const termName = chosenType === 'term' ? chosenTerm.trim() : '';
          const stamp = chosenType && typeStamp(chosenType, chosenType === 'term' ? (termName ? `Term Card — the definition of “${termName}”` : 'Term Card — a Term list: its Side successors are its terms') : null, chosenType === 'model' ? chosenFacet : null, chosenFacet ? chosenEmphasis : null, chosenFacet ? null : chosenLevel);
          if (stamp) {
            preview.prepend(h('div', { class: 'card-meta' }, stamp,
              chosenType === 'term' ? h('span', { class: 'term-pick-note', text: termName ? `defines “${termName}”` : 'Term list' }) : null));
          }
          wireMarkdown(preview, readOnlyMarkdown(card));
          const termIssue = chosenType === 'term' ? ZtDraft.termNameIssue(chosenTerm) : null;
          if (termIssue) setMsg(termIssue, 'err');
          else if (!bib || !msg.classList.contains('err')) setMsg(rendered.error || (literature ? 'The title comes from BibTeX.' : ''), rendered.error ? 'err' : null);
          await hubPrecheck();
        } catch (error) { setMsg(error.message, 'err'); }
      }, 160);

      const figureStatus = h('span', { class: 'desk-figure-status', role: 'status' });
      const setFigureStatus = (message, error = false) => {
        figureStatus.textContent = message;
        figureStatus.classList.toggle('err', error);
      };
      const refuseImageDuringSave = () => {
        if (!saving) return false;
        setFigureStatus('Save is in progress; wait for it to finish before adding images', true);
        return true;
      };
      const saveCaret = () => ({ start: text.selectionStart, end: text.selectionEnd, gen: editGen });
      function insertMarkdownSafely(markdown, caret) {
        if (saving || !text.isConnected || readonlyBody) return null;
        const value = text.value;
        const unchanged = editGen === caret.gen;
        const start = clampInsertionPoint(value, unchanged ? caret.start : text.selectionStart);
        const end = unchanged ? clampInsertionPoint(value, caret.end).at : start.at;
        const before = value.slice(0, start.at);
        const after = value.slice(end);
        const lead = !before || before.endsWith('\n\n') ? '' : before.endsWith('\n') ? '\n' : '\n\n';
        const trail = !after || after.startsWith('\n\n') ? '' : after.startsWith('\n') ? '\n' : '\n\n';
        const snippet = lead + markdown + trail;
        const gen = editGen;
        text.focus();
        text.setSelectionRange(start.at, end);
        let inserted = false;
        try { inserted = document.execCommand('insertText', false, snippet); } catch { /* use the range fallback */ }
        if (!inserted) text.setRangeText(snippet, start.at, end, 'end');
        if (editGen === gen) text.dispatchEvent(new Event('input', { bubbles: true }));
        return { belowTitle: start.belowTitle, caret: saveCaret() };
      }

      async function uploadImages(files, caret) {
        if (refuseImageDuringSave() || !text.isConnected) return;
        pendingUploads += 1;
        syncSaveDisabled();
        try {
          const errors = [];
          let belowTitle = false;
          for (const file of files) {
            if (!text.isConnected) return;
            setFigureStatus('Uploading image…');
            try {
              const uploaded = await uploadLocalImage(file);
              const inserted = insertMarkdownSafely(uploaded.markdown, caret);
              if (!inserted) return;
              belowTitle ||= inserted.belowTitle;
              caret = inserted.caret;
            } catch (error) { errors.push(`${file.name || 'Image'}: ${error.message}`); }
          }
          if (!text.isConnected) return;
          const note = belowTitle ? 'Inserted below title (images belong in the Card body)' : '';
          setFigureStatus([note, ...errors].filter(Boolean).join(' · ') || 'Image Markdown inserted', errors.length > 0);
        } finally {
          pendingUploads -= 1;
          syncSaveDisabled();
          if (!pendingUploads && msg.textContent === uploadWaitMessage) setMsg('');
        }
      }

      const menu = h('div', { class: 'figure-menu', hidden: true });
      const menuButton = h('button', {
        class: 'figure-btn', type: 'button', 'aria-expanded': 'false', text: '＋ Image or document',
        onclick: () => {
          if (!menu.hidden) { closeMenu(); return; }
          menu.hidden = false;
          menuButton.setAttribute('aria-expanded', 'true');
          document.addEventListener('click', onOutside, true);
          document.addEventListener('keydown', onMenuKey, true);
          menu.firstElementChild.focus();
        },
      });
      syncSaveDisabled();
      const menuWrap = h('span', { class: 'figure-menu-wrap' }, menuButton, menu);
      function closeMenu() {
        menu.hidden = true;
        menuButton.setAttribute('aria-expanded', 'false');
        document.removeEventListener('click', onOutside, true);
        document.removeEventListener('keydown', onMenuKey, true);
      }
      function onOutside(event) { if (!menuWrap.contains(event.target)) closeMenu(); }
      function onMenuKey(event) {
        if (event.key !== 'Escape') return;
        event.preventDefault();
        event.stopImmediatePropagation();
        closeMenu();
        menuButton.focus();
      }
      for (const [kind, label] of [['local', 'Local image…'], ['figures', 'Scholar Archive figure…'], ['documents', 'Scholar Archive document…']]) {
        menu.append(h('button', { type: 'button', text: label, onclick: async () => {
          if (refuseImageDuringSave()) return;
          const caret = saveCaret();
          closeMenu();
          try {
            if (kind === 'local') {
              const files = await pickLocalImages();
              if (files.length) await uploadImages(files, caret);
              else if (text.isConnected) text.focus();
            } else {
              const markdown = await pickFigure(kind, card);
              if (!text.isConnected || refuseImageDuringSave()) return;
              if (!markdown) { text.focus(); return; }
              const inserted = insertMarkdownSafely(markdown, caret);
              setFigureStatus(inserted?.belowTitle ? 'Inserted below title (images belong in the Card body)' : '');
            }
          } catch (error) { if (text.isConnected) setFigureStatus(error.message, true); }
        } }));
      }

      const markdownTools = readonlyBody
        ? h('span', { class: 'markdown-tools' }, 'Markdown is read-only while editing BibTeX.',
          h('button', { class: 'figure-btn', type: 'button', text: 'Edit Card text', onclick: () => {
            if (!saveBtn.disabled && doCancel()) Promise.resolve().then(onEditText).catch(fail);
          } }))
        : h('span', { class: 'markdown-tools' }, PORTABLE ? null : menuWrap,
          h('span', { text: '[[ links and term uses · text below the reverse-links marker is generated' }));
      const pane = h('div', { class: 'pane' + (hub ? ' hub-pane' : '') },
        bib ? h('div', { class: 'pane-label' }, h('span', { text: 'BibTeX metadata' })) : null,
        bib,
        h('div', { class: 'pane-label markdown-label' }, h('span', { text: 'Markdown' }), markdownTools),
        text,
        figureStatus,
        hub ? h('div', { class: 'hub-check' }, h('div', { class: 'pane-label' }, h('span', { text: 'Hub precheck' })), hubFaults) : null,
      );
      if (!readonlyBody && !PORTABLE) {
        text.addEventListener('paste', (event) => {
          const transfer = event.clipboardData;
          if (!transfer) return;
          const items = Array.from(transfer.items || []).filter((item) => item.kind === 'file' && item.type.startsWith('image/'));
          let files = items.map((item) => item.getAsFile()).filter(Boolean);
          if (!files.length) files = Array.from(transfer.files || []).filter((file) => file.type.startsWith('image/'));
          if (!files.length) return;
          event.preventDefault();
          if (refuseImageDuringSave()) return;
          uploadImages(files, saveCaret());
        });
        const dragOver = (event) => {
          if (!hasImageFiles(event.dataTransfer)) return;
          event.preventDefault();
          event.stopPropagation();
          event.dataTransfer.dropEffect = 'copy';
          text.classList.add('drop-target');
        };
        const dragLeave = (event) => {
          if (!pane.contains(event.relatedTarget)) text.classList.remove('drop-target');
        };
        const drop = (event) => {
          text.classList.remove('drop-target');
          const files = Array.from(event.dataTransfer?.files || []).filter((file) => file.type.startsWith('image/')
            || /\.(?:png|jpe?g|gif|webp|bmp|svg)$/i.test(file.name));
          if (!files.length) return;
          event.preventDefault();
          event.stopPropagation();
          if (refuseImageDuringSave()) return;
          uploadImages(files, saveCaret());
        };
        for (const target of [text, pane]) {
          target.addEventListener('dragover', dragOver);
          target.addEventListener('dragleave', dragLeave);
          target.addEventListener('drop', drop);
        }
      }

      const close = openOverlay(h('div', { class: 'sheet-dlg', role: 'dialog' },
        h('div', { class: 'dlg-head' }, h('h3', { text: heading }), typePick),
        replyBar,
        hubBar,
        h('div', { class: 'dlg-body' },
          pane,
          h('div', { class: 'pane' }, h('div', { class: 'pane-label' }, h('span', { text: 'Preview' })), preview),
        ),
        deskCheck,
        h('div', { class: 'dlg-foot' }, msg, cancelBtn, saveBtn),
        completion,
      ));

      const previousSession = openEditorSession;
      const existingAddress = card?.address ?? (hub?.destination?.how === 'edit' ? hub.destination.at : null);
      const session = existingAddress ? {
        cardId: card?.card_id,
        address: existingAddress,
        isOpen: () => text.isConnected,
        focusAndSelectOccurrence(index, sha, renderedCard) {
          text.focus();
          const sourceCard = card ?? (renderedCard ? { ...renderedCard, text: hub.destination.base } : null);
          const sameDraft = !renderedCard || sourceCard?.authored_fingerprint === renderedCard.authored_fingerprint;
          const range = sameDraft ? draftFigureRange(sourceCard, text.value, index, sha) : null;
          if (!range) { setFigureStatus('Find the figure in the Markdown pane. Its source could not be selected.'); return; }
          text.setSelectionRange(range.start, range.end);
          const line = text.value.slice(0, range.start).split('\n').length;
          text.scrollTop = Math.max(0, line - 3) * (parseFloat(getComputedStyle(text).lineHeight) || 20);
        },
      } : null;
      if (session) openEditorSession = session;
      const finish = (address) => {
        closeMenu();
        if (session && openEditorSession === session) openEditorSession = previousSession?.isOpen() ? previousSession : null;
        close();
        resolve(address);
      };
      const doSave = async () => {
        if (pendingUploads > 0) {
          setMsg(uploadWaitMessage, 'err');
          return;
        }
        if (saving) return;
        if (hub && !(hubCheck && hubCheck.ok)) {
          setMsg('the hub precheck must pass before Save; fix the named faults', 'err');
          return;
        }
        const termIssue = chosenType === 'term' ? ZtDraft.termNameIssue(chosenTerm) : null;
        if (termIssue) { setMsg(termIssue, 'err'); termInput.focus(); return; }
        saving = true;
        syncSaveDisabled();
        paintDeskCheck(null);
        try {
          // The last argument is the term name, only for a Term Card: every other type saves none.
          const address = await save(text.value, bib ? bib.value : undefined, chosenType, chosenType === 'model' ? chosenFacet : '', chosenType === 'model' && chosenFacet ? chosenEmphasis : '', chosenType === 'model' && !chosenFacet ? chosenLevel : '', chosenType === 'term' ? chosenTerm.trim() : '');
          if (address !== undefined) finish(address);
        } catch (error) {
          // The draft stays in the desk: a refused Save (a Tree Lock refusal included) only says why.
          // A Card-check refusal (S04, #146) says it in its own lines: one headline here, the fault
          // lines on the slip. It offers no Lock panel, and nothing saves again on its own.
          const refused = ZtDraft.checkRefusal(error.check);
          setMsg(refused ? refused.headline : error.message, 'err');
          paintDeskCheck(refused);
          if (error.refusal && !refused) {
            msg.append(' ', h('button', {
              class: 'lock-open', type: 'button', text: 'Lock panel',
              title: 'Open the lock panel over this desk; your text stays here',
              // The panel opens at the refused tree's Lock (S05, #128), its Unlock tree in reach.
              onclick: () => lockPanel(ZtLock.refusalTree(error.refusal)).catch(fail),
            }));
          }
        } finally {
          saving = false;
          syncSaveDisabled();
        }
      };
      const doCancel = () => {
        if (dirty && !window.confirm('Discard your changes to this card?')) return false;
        finish(null);
        return true;
      };
      saveBtn.addEventListener('click', doSave);
      cancelBtn.addEventListener('click', doCancel);

      // [[ completion (S14, #161): two groups, each row inserting exactly what it says. A Term use
      // `[[name@address]]` names a Term head by its term name, its book and address telling two
      // heads of one name apart; an ordinary reasoned Link `[[address]]` cites a Card, the same
      // Term Card included, since a claim about a definition is not a use of the word. The rows
      // come from `ZtDraft.linkCompletions`; no address is ever made up.
      let options = [];
      let selected = 0;
      const completionResults = new Map();
      let completionTicket = 0;
      const typedLink = () => ZtDraft.linkTyped(text.value.slice(0, text.selectionStart));
      const hideCompletion = () => { completionTicket++; completion.hidden = true; options = []; };
      const paintCompletion = (typed) => {
        if (!options.length) { completion.hidden = true; return; }
        selected = Math.min(selected, options.length - 1);
        const row = (option, index) => h('button', {
          class: (option.kind === 'term' ? 'cmp-term' : 'cmp-cite') + (index === selected ? ' on' : ''),
          title: option.kind === 'term'
            ? `Term use: inserts [[${option.insert}]] — the word “${option.label}” for the term ${option.term} defined at ${option.address}`
            : `Reasoned Link: inserts [[${option.insert}]]; say why you cite it`,
          onmousedown: (event) => { event.preventDefault(); accept(option, typed.length); },
        }, option.kind === 'term'
          ? [h('span', { class: 'syntax' }, h('span', { class: 'cmp-word', text: option.label }), h('span', { class: 'cmp-at', text: '@' + option.address })),
            h('span', { class: 'desc' }, h('span', { class: 'cmp-book', text: option.book.title || option.book.tree }), option.book.title ? h('span', { class: 'cmp-tree', text: option.book.tree }) : null)]
          : [h('span', { class: 'syntax', text: option.address }), h('span', { class: 'desc' }, titleNodes(option.title || '(untitled)'))]);
        const terms = options.filter((option) => option.kind === 'term');
        const links = options.filter((option) => option.kind === 'link');
        // The group holding the closest match comes first (S29, #171), so the top row is the one
        // Enter takes: `ZtDraft.linkCompletions` already ranks both groups on one scale.
        const termGroup = terms.length ? [h('div', { class: 'group', text: 'Use the term' }), ...terms.map((option) => row(option, options.indexOf(option)))] : [];
        const linkGroup = links.length ? [h('div', { class: 'group', text: terms.length ? 'Cite the card (a reasoned Link)' : 'Link to card' }), ...links.map((option) => row(option, options.indexOf(option)))] : [];
        completion.replaceChildren(...(options[0].kind === 'link' ? [...linkGroup, ...termGroup] : [...termGroup, ...linkGroup]));
        placeCompletion();
      };
      const complete = (typed, remote = []) => {
        const candidates = new Map(remote.map((node) => [node.address, node]));
        for (const node of localNodes()) candidates.set(node.address, { ...candidates.get(node.address), ...node });
        options = ZtDraft.linkCompletions([...candidates.values()], typed, 8);
        paintCompletion(typed);
      };
      const searchCompletion = debounce(async (typed, query, ticket) => {
        const current = () => ticket === completionTicket && document.activeElement === text && typedLink() === typed
          && ZtFeatures.allows(state.features, 'search');
        if (!current()) return;
        try {
          const { results } = await plainSearch(query);
          if (!current()) return;
          // Older search results carry the Card type but omit the computed Term role.
          const terms = results.filter((node) => node.type === 'term' && !node.term_role
            && !lookupNode(node.address)?.term_role).slice(0, 8);
          const details = new Map(await Promise.all(terms.map(async (node) => {
            const card = await cardAt(node.address).catch(() => null);
            return [node.address, card ? cardSummary(card) : node];
          })));
          const found = results.map((node) => details.has(node.address) ? { ...node, ...details.get(node.address) } : node);
          if (!current()) return;
          lruSet(completionResults, `${state.revision}:${query}`, found, 24);
          complete(typed, found);
        } catch { /* local candidates are still available */ }
      }, 120);
      const showCompletion = () => {
        const typed = typedLink();
        if (typed === null) return hideCompletion();
        const at = typed.indexOf('@');
        const query = (at < 0 ? typed : typed.slice(at + 1).trim() || typed.slice(0, at)).trim();
        const ticket = ++completionTicket;
        const found = lruGet(completionResults, `${state.revision}:${query}`);
        complete(typed, found);
        if (query && !found && ZtFeatures.allows(state.features, 'search')) searchCompletion(typed, query, ticket);
      };
      /**
       * Lay the menu beside the caret's line, never over it (S29, #171): below the line when it
       * fits, above it when the space below is short, and keep the chosen row in view.
       */
      const placeCompletion = () => {
        const line = caretLine(text, text.selectionStart);
        // The menu lies on the dialog's layer, not inside the desk: the desk's rise transform would
        // make it the menu's containing block and shift a `fixed` menu off the window coordinates.
        const layer = text.closest('.layer');
        if (layer && completion.parentElement !== layer) layer.append(completion);
        Object.assign(completion.style, { position: 'fixed', right: 'auto', bottom: 'auto', maxHeight: 'none' });
        completion.hidden = false;
        const place = ZtDraft.menuPlace({
          lineTop: line.top, lineBottom: line.bottom, left: line.left - 10,
          menuHeight: Math.min(completion.scrollHeight + 2, window.innerHeight * 0.6), menuWidth: 380,
          viewWidth: window.innerWidth, viewHeight: window.innerHeight,
        });
        Object.assign(completion.style, { top: place.top + 'px', left: place.left + 'px', width: place.width + 'px', maxHeight: place.maxHeight + 'px' });
        completion.classList.toggle('cmp-above', place.above);
        const on = completion.querySelector('button.on');
        if (on) {
          completion.scrollTop = ZtDraft.rowScroll({
            rowTop: on.offsetTop, rowHeight: on.offsetHeight, scrollTop: completion.scrollTop, viewHeight: completion.clientHeight,
          });
        }
      };
      text.addEventListener('scroll', () => { if (!completion.hidden) placeCompletion(); });
      /** Replace the typed text after `[[` with the row's exact insert and close the macro. */
      const accept = (option, typed) => {
        const at = text.selectionStart;
        const after = text.value.slice(at);
        const closing = after.startsWith(']]') ? '' : ']]';
        text.setRangeText(option.insert + closing, at - typed, at, 'end');
        if (!closing) text.selectionStart = text.selectionEnd = at - typed + option.insert.length + 2;
        hideCompletion();
        editGen += 1;
        dirty = true;
        update();
      };

      text.addEventListener('input', () => { editGen += 1; dirty = true; selected = 0; showCompletion(); update(); });
      text.addEventListener('blur', () => setTimeout(hideCompletion, 120));
      if (bib) bib.addEventListener('input', () => { dirty = true; update(); });
      const keys = (event) => {
        if (!completion.hidden && event.target === text) {
          if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
            event.preventDefault();
            selected = (selected + (event.key === 'ArrowDown' ? 1 : options.length - 1)) % options.length;
            const typed = typedLink();
            if (typed === null) hideCompletion();
            else paintCompletion(typed);
            return;
          }
          if (event.key === 'Enter' || event.key === 'Tab') {
            event.preventDefault();
            const typed = ZtDraft.linkTyped(text.value.slice(0, text.selectionStart));
            accept(options[selected], typed === null ? 0 : typed.length);
            return;
          }
          if (event.key === 'Escape') { event.preventDefault(); hideCompletion(); return; }
        }
        if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 's') { event.preventDefault(); doSave(); }
        else if (event.key === 'Escape') { event.preventDefault(); doCancel(); }
        else if (event.key === 'Tab' && event.target.tagName === 'TEXTAREA' && !event.target.readOnly && !event.shiftKey) {
          event.preventDefault();
          event.target.setRangeText('  ', event.target.selectionStart, event.target.selectionEnd, 'end');
          if (event.target === text) event.target.dispatchEvent(new Event('input', { bubbles: true }));
        }
      };
      text.addEventListener('keydown', keys);
      if (bib) bib.addEventListener('keydown', keys);
      update();
      (bib && (readonlyBody || !bib.value) ? bib : text).focus();
      if (!bib) {
        // Put the caret after the title heading, ready to type.
        const firstLine = text.value.indexOf('\n');
        const caret = text.value.startsWith('# \n') ? 2 : firstLine < 0 ? text.value.length : Math.min(text.value.length, firstLine + 2);
        text.setSelectionRange(caret, caret);
      }
      if (focusImage) session?.focusAndSelectOccurrence(focusImage.index, focusImage.sha);
    });
  }

  /**
   * The window box of the line that holds a textarea's caret (S29, #171): `{top, bottom, left}`,
   * read from a hidden copy of the textarea that wraps its text the same way, so the `[[`
   * completion can stand beside the line instead of over it.
   */
  function caretLine(area, index) {
    const style = getComputedStyle(area);
    const mirror = document.createElement('div');
    for (const name of ['fontStyle', 'fontVariant', 'fontWeight', 'fontStretch', 'fontSize', 'lineHeight', 'fontFamily',
      'letterSpacing', 'wordSpacing', 'textIndent', 'textTransform', 'tabSize', 'paddingTop', 'paddingRight', 'paddingBottom', 'paddingLeft']) {
      mirror.style[name] = style[name];
    }
    const inner = area.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight);
    Object.assign(mirror.style, {
      position: 'absolute', visibility: 'hidden', top: '0', left: '-9999px', boxSizing: 'content-box', border: '0',
      width: Math.max(0, inner) + 'px', whiteSpace: 'pre-wrap', overflowWrap: 'break-word', wordBreak: style.wordBreak,
    });
    mirror.textContent = area.value.slice(0, index);
    const mark = document.createElement('span');
    mark.textContent = '​';
    mirror.append(mark);
    document.body.append(mirror);
    const rect = area.getBoundingClientRect();
    const top = rect.top + area.clientTop + mark.offsetTop - area.scrollTop;
    const line = { top, bottom: top + (mark.offsetHeight || parseFloat(style.fontSize) * 1.5), left: rect.left + area.clientLeft + mark.offsetLeft - area.scrollLeft };
    mirror.remove();
    // A caret scrolled out of the textarea still keeps the menu beside the visible text.
    line.top = Math.max(rect.top, Math.min(line.top, rect.bottom));
    line.bottom = Math.max(line.top, Math.min(line.bottom, rect.bottom));
    return line;
  }

  // ------------------------------------------------------------- mutations
  /**
   * After a committed write: the save note, the refreshed cabinet, the Card. A write the Card check
   * read (S04, #146) adds its check slip under the note — `result` when the caller holds the answer,
   * else the one its desk save kept — and new advice marks the note (`.toast.warn`).
   */
  async function afterChange(address, message, result) {
    const note = ZtDraft.checkNote(result || accepted);
    accepted = null;
    if (message) toast(message, note && note.fresh ? 'warn' : null, null, note ? checkSlip(note) : null);
    const hash = location.hash;
    const navigation = state.navigation;
    const subject = actionSubject();
    const followResult = subject.kind !== 'pending' && !(subject.kind === 'coordinate' && address === subject.card?.address);
    await refresh(undefined, { followRemoved: !followResult });
    if (followResult && location.hash === hash && state.navigation === navigation) go(address);
  }

  /** A new Card; `preset` may give its title and body, and lay it on the Table once saved. */
  async function newCard(kind, title, preset = {}) {
    if (notInPortable('Writing a Card')) return;
    if (kind !== 'topic' && !state.card) throw new Error(`${kind === 'side' ? 'b' : 'n'} needs a Card; use go <target> first`);
    const parent = state.card;
    if (kind === 'direct' && parent.direct) throw new Error(`direct successor already exists: ${parent.direct.address}`);
    if (kind === 'side' && parent.context !== 'regular') {
      throw new Error(`side successors cannot start from a ${parent.kind === 'literature' ? 'Literature' : 'Topic'} Card`);
    }
    if (kind !== 'topic') gateWrite(parent, kind);
    const heading = kind === 'topic' ? `New Topic · ${wsLabel(state.workspace)} workspace`
      : kind === 'direct' ? `New direct successor of ${parent.address}` : `New side successor of ${parent.address}`;
    // Same template as the terminal: heading, blank line, body line, marker.
    const initial = `# ${kind === 'topic' ? title || '' : preset.title || ''}\n\n${preset.body ? preset.body + '\n' : ''}\n<!-- zt:reverse-links -->\n`;
    const address = await openEditor({
      heading,
      initial,
      // Every successor is a Regular Card, so it may be an Event, Model, Hub, or Term Card.
      cardType: kind === 'topic' ? null : 'idea',
      save: (text, _bibtex, type, facet, emphasis, level, term) => api('create', { kind, at: parent?.address, text, workspace: state.workspace, type: type || undefined, facet: facet || undefined, emphasis: emphasis || undefined, level: level || undefined, term: ZtDraft.termField(type, term, 'create') }).then(keep),
    });
    if (!address) return;
    await afterChange(address, `created ${address}`);
    if (preset.onTable) { pull([address]); renderStage(); }
  }

  // A Reply answers one agent Card from the human Workspace (S18, #99). The four words are the
  // Relation kinds a Link can announce; the selector supplies the prefix, and changing it never
  // rewrites text the reader composed. The reply is filed in a human Topic, never under the agent
  // Card: its Link and the generated Reverse link carry the connection across the Workspaces.
  const REPLY_KINDS = [
    ['印证', 'the card shows or supports this'],
    ['反驳', 'this counters the card'],
    ['放宽', 'this relaxes one of its assumptions'],
    ['对应', 'the same mechanism holds elsewhere'],
  ];
  const REPLY_DEFAULT_TOPIC = '回应';

  /** The human Topic the reader replied in last, while it still exists. */
  function replyRecentTopic() {
    const wanted = store.get('zt-reply-topic');
    if (!wanted) return null;
    const tree = state.overview?.trees.find((node) => node.root === wanted && node.kind === 'topic' && node.workspace === 'human');
    return tree ? rootSummary(tree) : null;
  }

  /** The human Topics a reply may be filed in, the last used one first. */
  function replyDestinations() {
    const recent = replyRecentTopic();
    const topics = (state.overview?.trees || [])
      .filter((node) => node.kind === 'topic' && node.workspace === 'human')
      .map(rootSummary)
      .sort((a, b) => String(a.address).localeCompare(String(b.address), undefined, { numeric: true }));
    const list = [];
    if (recent) list.push(recent);
    for (const topic of topics) if (!list.some((seen) => seen.address === topic.address)) list.push(topic);
    return list;
  }

  /**
   * Reply to one agent Card: the Card the reader has open, or the distant Card the slot names.
   * The human Card is written in the writing desk and filed in a human Topic.
   */
  async function replyTo(card = state.card) {
    if (notInPortable('Reply')) return;
    if (!ZtFeatures.allows(state.features, 'reply')) throw new Error(ZtFeatures.offNote('reply'));
    if (!card) throw new Error('r needs a Card; use go <target> first');
    if (card.workspace !== 'agent') {
      throw new Error('Reply answers an agent Card; open one of the agent workspace first (w switches workspace)');
    }
    if (!card.card_id) throw new Error('this Card view carries no card ID; reload the page and try again');
    if (!card.authored_fingerprint) throw new Error('this Card view carries no authored fingerprint; reload the page and try again');
    const target = { address: card.address, card_id: card.card_id, title: card.title || '', fingerprint: card.authored_fingerprint };
    const destinations = replyDestinations();
    // The last Topic used wins; with none, the desk offers the default Topic or creating it on Save.
    const recent = replyRecentTopic();
    const chosen = ZtDraft.replyDestination(destinations, recent ? recent.address : null, REPLY_DEFAULT_TOPIC);
    const draft = {
      destination: chosen,
      destinationIndex: chosen ? destinations.indexOf(chosen) : -1,
      relation: 0,
      note: h('span', { class: 'reply-note' }),
    };
    const address = await openEditor({
      heading: 'Reply · human workspace',
      initial: ZtDraft.replyDraft(REPLY_KINDS[draft.relation][0], target.address),
      cardType: null,
      reply: { target, destinations, draft, kinds: REPLY_KINDS, fallback: REPLY_DEFAULT_TOPIC },
      save: async (text) => {
        const result = await api('reply', {
          at: target.address,
          card_id: target.card_id,
          base: target.fingerprint,
          text,
          topic: draft.destination ? draft.destination.address : undefined,
        });
        if (result.saved) {
          // Remember the destination only after the save succeeded, so a refused reply leaves the
          // previous preference alone.
          store.set('zt-reply-topic', result.destination.topic);
          return keep(result);
        }
        // A refusal keeps the draft: show the fresh context the reader must decide against, take its
        // new fingerprint so a renewed Save is checked against the Card they now see, and stop.
        if (result.target && result.reason === 'target_changed') {
          if (result.target.card_id) target.card_id = result.target.card_id;
          if (result.target.address) target.address = result.target.address;
          if (result.target.authored_fingerprint) target.fingerprint = result.target.authored_fingerprint;
          if (result.target.title) target.title = result.target.title;
        }
        draft.note.textContent = result.detail || 'the reply was not saved';
        draft.note.className = 'reply-note err';
        // A destination locked since the desk opened (S05, #128): the draft and the chosen Topic
        // stay as they are; the refusal names the Locked tree, so the desk offers its lock panel.
        // Nothing retries on its own and nothing is unlocked.
        const error = new Error(result.detail || 'the reply was not saved');
        if (result.reason === 'locked_destination' && result.refusal) error.refusal = result.refusal;
        // A Card-check refusal (S04, #146) hands its lines to the desk, like any other save.
        if (result.reason === 'card_check' && result.check) error.check = result.check;
        throw error;
      },
    });
    if (!address) return;
    await afterChange(address, `replied to ${target.address}`);
  }

  async function newLiterature() {
    const address = await openEditor({
      heading: `New Literature Card · ${wsLabel(state.workspace)} workspace`,
      initial: '',
      literature: {},
      bibtex: '',
      bibtexCheck: async (bibtex) => {
        const checked = await api('literature/check', { bibtex });
        if (checked.exists) return { ...checked, warn: true, note: `Literature Card \`${checked.citation_key}\` already exists` };
        return { ...checked, note: `Citation key ${checked.citation_key} · “${checked.title}”` };
      },
      save: (text, bibtex) => api('literature', { bibtex, text, workspace: state.workspace }).then(keep),
    });
    if (address) await afterChange(address, `created ${address}`);
  }

  async function editCard() {
    if (notInPortable('Editing a Card')) return;
    const card = state.card;
    if (!card) throw new Error('e needs a Card; use go <target> first');
    gateWrite(card, 'edit');
    if (card.kind === 'literature') {
      const part = await choosePart();
      if (part === 'metadata') return editMetadata(await cardWith(card, 'text'));
      if (part !== 'text') return;
    }
    return editCardText(card);
  }

  async function editCardText(card, focusImage = null) {
    gateWrite(card, 'edit');
    // The desk starts from the stored text, which the lean Card answer leaves out (#255).
    if (card.text == null) {
      const fingerprint = card.authored_fingerprint;
      card = await cardWith(card, 'text');
      if (card.authored_fingerprint !== fingerprint) focusImage = null;
    }
    const address = await openEditor({
      heading: `Edit ${card.address}`,
      initial: card.text,
      card,
      focusImage,
      literature: card.kind === 'literature' ? { title: card.title } : null,
      cardType: card.context === 'regular' ? card.type || 'idea' : null,
      facet: card.facet,
      emphasis: card.emphasis,
      level: card.level,
      term: card.term,
      // A Term Card always sends its name, so an emptied field clears it (a Term list); retyping
      // away from Term sends none and the server clears the name with the type.
      save: (text, _bibtex, type, facet, emphasis, level, term) => api('edit', {
        at: card.address, text, base: card.text, type: type || undefined,
        facet: type === 'model' ? facet || '' : undefined, emphasis: type === 'model' ? emphasis || '' : undefined,
        level: type === 'model' && !facet ? level || '' : undefined,
        term: ZtDraft.termField(type, term, 'edit'),
      }).then(keep),
    });
    if (address) await afterChange(address, `saved ${address}`);
  }

  /**
   * `ty <idea|event|finding|model|hub|term|cited> [<facet|name>]`: change only the current Regular Card's
   * type and facet, or its type and term name. For `term` the rest of the line is the term name;
   * none makes a Term list (and clears a name the Card had).
   */
  async function setCardType(type, rest) {
    const card = state.card;
    if (!CARD_TYPES[type]) throw new Error(`unknown card type \`${type}\`; expected idea, event, finding, model, hub, term, or cited`);
    if (card.context !== 'regular') throw new Error('only Regular Cards can be Event, Finding, Model, Hub, Term, or Cited Cards');
    const facet = type === 'term' ? '' : rest;
    const name = type === 'term' ? String(rest || '').trim() : '';
    if (facet && type !== 'model') throw new Error('only Model Cards can have a Model facet');
    const issue = ZtDraft.termNameIssue(name);
    if (issue) throw new Error(issue);
    gateWrite(card, 'type');
    const result = await api('edit', {
      at: card.address, type, facet: type === 'model' ? facet || '' : undefined, term: ZtDraft.termField(type, name, 'edit'),
    });
    await afterChange(result.address, facet
      ? `${result.address} is the ${facetLabel(facet)} part of its model`
      : type === 'term'
        ? `${result.address} is a Term Card: ${name ? `the definition of “${name}”` : 'a Term list'}`
        : `${result.address} is ${type === 'idea' ? 'an Idea' : type === 'event' ? 'an Event' : type === 'finding' ? 'a Finding' : type === 'hub' ? 'a Hub' : 'a Model'} Card`, result);
  }

  function choosePart() {
    return new Promise((resolve) => {
      let open = true;
      const pick = (part) => { open = false; close(); resolve(part); };
      const close = openOverlay(h('div', { class: 'sheet-dlg narrow', role: 'dialog' },
        h('div', { class: 'dlg-head' }, h('h3', { text: 'Edit Literature Card' })),
        h('div', { class: 'confirm-body' },
          h('p', { text: 'Which part do you want to edit?' }),
          h('div', { class: 'actions' },
            actionButton('Card text (Markdown)', 't', () => pick('text'), { primary: true }),
            actionButton('BibTeX metadata', 'm', () => pick('metadata')),
          ),
        ),
        h('div', { class: 'dlg-foot' }, h('span', { class: 'msg' }), h('button', { class: 'btn', text: 'Cancel', onclick: () => pick(null) })),
      ));
      const onKey = (event) => {
        if (!open) { document.removeEventListener('keydown', onKey, true); return; }
        const key = event.key.toLowerCase();
        if (key === 't' || key === 'm' || key === 'escape') {
          event.preventDefault(); event.stopPropagation();
          document.removeEventListener('keydown', onKey, true);
          pick(key === 't' ? 'text' : key === 'm' ? 'metadata' : null);
        }
      };
      document.addEventListener('keydown', onKey, true);
    });
  }

  async function editMetadata(card) {
    gateWrite(card, 'bibtex');
    const address = await openEditor({
      heading: `Edit metadata · ${card.address}`,
      initial: card.text,
      card,
      readonlyBody: true,
      onEditText: () => editCardText(card),
      literature: { title: card.title },
      bibtex: card.bibtex,
      bibtexCheck: async (bibtex) => {
        const checked = await api('literature/check', { bibtex });
        if (checked.citation_key !== card.citation_key) {
          return { ...checked, warn: checked.exists, note: checked.exists
            ? `Citation key \`${checked.citation_key}\` conflicts with an existing Literature Card`
            : `Renames ${card.citation_key} → ${checked.citation_key} (the whole tree and every Link)` };
        }
        return { ...checked, note: `Citation key ${checked.citation_key}` };
      },
      save: async (_text, bibtex) => {
        let result = await api('metadata', { at: card.address, bibtex, base: card.text });
        if (result.confirm) {
          const ok = await confirmPlan('Rename Citation key', result.lines, result.confirm);
          if (!ok) return undefined;
          result = await api('metadata', { at: card.address, bibtex, base: card.text, confirm: result.confirm });
        }
        return keep(result);
      },
    });
    if (address) await afterChange(address, `saved ${address}`);
  }

  async function deleteCard() {
    if (notInPortable('Deleting a Card')) return;
    const card = state.card;
    if (!card) throw new Error('del needs a Card; use go <target> first');
    gateWrite(card, 'delete');
    const plan = await api('delete', { at: card.address });
    const ok = await confirmPlan(`Delete ${card.address}`, plan.lines, plan.confirm);
    if (!ok) return;
    // The plan's hash comes back with the word: a plan that changed meanwhile is refused as stale.
    const result = await api('delete', { at: card.address, confirm: plan.confirm, plan_hash: plan.plan_hash });
    const moved = Object.entries(result.moved || {});
    await afterChange(result.address || null,
      `deleted: ${result.deleted}` + (moved.length ? `\ncompacted:\n${moved.map(([a, b]) => `${a} -> ${b}`).join('\n')}` : ''));
  }

  /**
   * Move the open Card: to a free Location (`{ to }`) or into another Card's place
   * (`{ before }`, which moves that Card down), with its successors or `alone` (its Direct
   * successors close the gap). Without a target, ask: `0/3|a`, `before 0/2`, `alone before 0/2`.
   */
  async function moveCard(target, alone = false) {
    if (notInPortable('Moving a Card')) return;
    const card = state.card;
    if (!card) throw new Error('mv needs a Card; use go <target> first');
    if (card.context !== 'regular') throw new Error(card.kind === 'literature'
      ? 'Literature Card cannot be moved; edit metadata to change its Citation key'
      : 'Topic Cards cannot be moved');
    gateWrite(card, 'move');
    let where = target;
    if (!where) {
      const answer = await promptValue(`Move ${card.address}`,
        'New Location, or "before <location>" to take that card’s place. Start with "alone" to leave the successors behind:', card.address);
      if (!answer) return;
      const words = answer.trim().split(/\s+/);
      alone = words[0] === 'alone';
      const rest = alone ? words.slice(1) : words;
      if (rest.length === 2 && rest[0] === 'before') where = { before: rest[1] };
      else if (rest.length === 1 && rest[0] !== 'before') where = { to: rest[0] };
      else throw new Error('expected <new-location>, before <location>, or alone before <location>');
    }
    const request = { at: card.address, ...where, alone: alone || undefined };
    const plan = await api('move', request);
    const ok = await confirmPlan(`Move ${card.address}`, plan.lines, plan.confirm);
    if (!ok) return;
    const result = await api('move', { ...request, confirm: plan.confirm });
    await afterChange(result.address, `moved: ${Object.keys(result.moved).length}`);
  }

  /**
   * One tree change as one batch (S7, #235): preview the items, show the composed plan in one dialog
   * (type `apply`), then commit under the preview's plan hash. Every address names the Card that
   * held it when the batch starts, and the open Card is followed to its new address.
   */
  async function applyTree(title, items) {
    const run = `gui/${Date.now().toString(36)}`;
    const keyed = items.map((item, n) => ({ op_key: `${run}/1/step/i${n}`, client_ref: `g${n}`, ...item }));
    const preview = await api('batch', { items: keyed, preview: true, lean: true });
    if (preview.complete !== true) {
      const refusal = (preview.refusals || [])[0];
      throw new Error(refusal ? refusal.refusal.message || refusal.refusal.error : 'the change was refused');
    }
    const plan = preview.plan || {};
    const moved = Object.entries(plan.moved || {});
    const lines = [
      ...planMoves(moved, items),
      ...(plan.deleted || []).map((at) => `delete ${at}`),
      ...(plan.links_that_will_break || []).map((link) => `link that will break: ${link.source} -> ${link.target}`),
      `link macros rewritten: ${plan.link_macros_rewritten || 0}`,
    ];
    if (!(await confirmPlan(title, lines, 'apply'))) return null;
    const done = await api('batch', { items: keyed, confirm: preview.plan_hash });
    clearSpan();
    const open = state.card ? (plan.moved || {})[state.card.address] || state.card.address : null;
    await afterChange(open, `${title}: ${moved.length} moved${plan.deleted?.length ? `, ${plan.deleted.length} deleted` : ''}`);
    return done;
  }

  /**
   * The plan's renames for the dialog: first the Cards the gesture names (each with its branches),
   * in chain order, then the Cards that only shift to close the gap or make room. Both lists use the
   * addresses before the change, as the plan does.
   */
  function planMoves(moved, items) {
    const named = [];
    for (const { arguments: a = {} } of items) {
      if (a.from && a.through) {
        let at = a.from;
        named.push(at);
        for (let step = 0; step < 500 && at !== a.through; step++) { at = nextDirect(at); named.push(at); }
      }
      for (const key of ['at', 'from', 'through']) if (a[key]) named.push(a[key]);
      for (const child of a.side || []) named.push(child);
      for (const span of a.direct || []) named.push(...span);
    }
    const owner = (old) => named.findIndex((at) => old === at || old.startsWith(`${at}|`));
    const line = ([old, now]) => `${old} -> ${now}`;
    const yours = moved.filter(([old]) => owner(old) >= 0)
      .sort(([a], [b]) => owner(a) - owner(b) || (a < b ? -1 : 1));
    const shifted = moved.filter(([old]) => owner(old) < 0);
    if (!yours.length) return moved.map(line);
    return [
      `Your cards (${yours.length}):`, ...yours.map(line),
      ...(shifted.length ? ['', `Shifted to close the gap or make room (${shifted.length}):`, ...shifted.map(line)] : []),
    ];
  }

  // The span marked on the Map: from the open card through an Alt-clicked card on its Direct chain.
  const spanMark = { treeId: null, revision: null, from: null, through: null, coordIds: new Set() };
  const mapHostId = () => state.conn?.tree.tree_id ?? state.tree?.tree_id ?? state.prepared?.rawTree?.tree_id ?? state.tree?.tree ?? null;
  const legacyMapStructure = new WeakMap();
  function mapStructure(outline) {
    if (outline.directOf && outline.sidesOf) return outline;
    let structure = legacyMapStructure.get(outline);
    if (structure) return structure;
    const directOf = new Map();
    const sidesOf = new Map();
    for (const [id, { parent, edge }] of outline.card) {
      if (parent == null) continue;
      if (edge === 'direct') directOf.set(parent, id);
      if (edge === 'side') {
        if (!sidesOf.has(parent)) sidesOf.set(parent, []);
        sidesOf.get(parent).push(id);
      }
    }
    structure = { directOf, sidesOf };
    legacyMapStructure.set(outline, structure);
    return structure;
  }

  function resetSpanMark() {
    Object.assign(spanMark, { treeId: null, revision: null, from: null, through: null });
    spanMark.coordIds.clear();
  }

  function spanActive() {
    if (!spanMark.from) return false;
    if (spanMark.treeId === mapHostId() && spanMark.revision === state.revision) return true;
    resetSpanMark();
    return false;
  }

  const nextDirect = (at) => (/[/|]\d+$/.test(at) ? at.replace(/(\d+)$/, (n) => String(Number(n) + 1)) : at.includes('/') ? `${at}|1` : `${at}/1`);
  const spanRows = () => state.outline?.byCoordId ?? state.byCoordId;
  const isFilingStation = (row) => !!row && row.status !== 'missing' && row.is_filing !== false;
  function resolveSpan(from, through) {
    const ids = new Set();
    const rows = spanRows();
    if (!rows.size) {
      let at = from;
      for (let step = 0; step <= 500; step++, at = nextDirect(at)) {
        ids.add(at);
        if (at === through) return ids;
      }
      return null;
    }
    const outline = state.outline;
    if (!outline) return null;
    const filingId = (address) => {
      const id = outline.byHome?.get(address) ?? state.tree?.byHome?.get(address)
        ?? outline.byCoord?.get(address) ?? state.tree?.byCoord?.get(address) ?? address;
      return isFilingStation(rows.get(id)) ? id : null;
    };
    const first = filingId(from);
    const last = filingId(through);
    if (first == null || last == null) return null;
    const { directOf } = mapStructure(outline);
    const seen = new Set();
    for (let at = first; at != null && !seen.has(at); at = directOf.get(at)) {
      seen.add(at);
      if (isFilingStation(rows.get(at))) ids.add(at);
      if (at === last) return ids;
    }
    return null;
  }

  function spanCards() {
    if (!spanActive()) return [];
    const rows = spanRows();
    return [...spanMark.coordIds].map((id) => rows.get(id)?.home_address ?? id);
  }
  function paintSpan() {
    const marked = spanActive();
    for (const el of document.querySelectorAll('#nodes .node')) {
      el.classList.toggle('in-span', marked && spanMark.coordIds.has(el.dataset.coordId ?? el.dataset.address));
    }
  }
  function markSpan(address) {
    if (!state.card) return;
    const from = state.card.address;
    const coordIds = resolveSpan(from, address);
    if (coordIds) {
      Object.assign(spanMark, { treeId: mapHostId(), revision: state.revision, from, through: address, coordIds });
    } else {
      resetSpanMark();
      toast(`${address} is not on the Direct chain after ${from}`);
    }
    paintSpan();
  }
  function clearSpan() { resetSpanMark(); paintSpan(); }

  /** Indent or outdent the open card, or the marked span that starts at it. */
  function outline(tool, through) {
    const at = state.card.address;
    const cards = spanCards();
    const last = through && through !== at ? through : cards[0] === at ? cards.at(-1) : at;
    return applyTree(`${tool === 'indent' ? 'Indent' : 'Outdent'} ${at}${last !== at ? '..' + last : ''}`, [{ tool, arguments: { at, through: last } }]);
  }

  /** Alt+↑ / Alt+↓: the open card one place up or down among its siblings. */
  async function stepCard(direction) {
    const card = state.card;
    const at = card.address;
    if (/\|[a-z]+$/.test(at)) {
      const parent = card.parent.address;
      const label = (a) => a.slice(a.lastIndexOf('|') + 1);
      const rank = (l) => [...l].reduce((n, c) => n * 26 + c.charCodeAt(0) - 96, 0);
      // A Card read carries only its first Side successor (#242); the reorder needs them all.
      const order = (await api('card?at=' + enc(parent) + '&sides=all')).sides.map((s) => s.address).sort((a, b) => rank(label(a)) - rank(label(b)));
      const index = order.indexOf(at);
      const other = index + direction;
      if (index < 0 || other < 0 || other >= order.length) return;
      [order[index], order[other]] = [order[other], order[index]];
      return applyTree(`Reorder ${parent}`, [{ tool: 'reorder', arguments: { parent, side: order } }]);
    }
    if (direction < 0) {
      if (!card.parent || card.parent.address.endsWith('/0') || !card.parent.address.includes('/')) return;
      return applyTree(`Move ${at} up`, [{ tool: 'move_span', arguments: { from: at, through: at, before: card.parent.address } }]);
    }
    if (!card.direct) return;
    return applyTree(`Move ${at} down`, [{ tool: 'move_span', arguments: { from: at, through: at, after: card.direct.address } }]);
  }

  // Drag a card (or the marked span it belongs to) onto another card: the upper third drops it in
  // that card's place, the middle third as its next Side branch, the lower third right after it.
  let dragFrom = null;
  const dropZone = (el, event) => {
    const box = el.getBoundingClientRect();
    const y = (event.clientY - box.top) / Math.max(1, box.height);
    return y < 1 / 3 ? 'before' : y > 2 / 3 ? 'after' : 'side_of';
  };
  const showDrop = (el, zone) => {
    el.classList.remove('drop-before', 'drop-side', 'drop-after');
    if (zone) el.classList.add(zone === 'side_of' ? 'drop-side' : `drop-${zone}`);
  };
  function wireDrag(el, key) {
    el.draggable = true;
    el.addEventListener('dragstart', (event) => {
      dragFrom = key;
      event.dataTransfer.setData('text/plain', el.dataset.address);
      event.dataTransfer.effectAllowed = 'move';
    });
    el.addEventListener('dragend', () => { dragFrom = null; });
    el.addEventListener('dragover', (event) => {
      if (!dragFrom || dragFrom === key) return;
      event.preventDefault();
      showDrop(el, dropZone(el, event));
    });
    el.addEventListener('dragleave', () => showDrop(el, null));
    el.addEventListener('drop', (event) => {
      event.preventDefault();
      const zone = dropZone(el, event);
      showDrop(el, null);
      const sourceKey = dragFrom;
      dragFrom = null;
      if (!sourceKey || sourceKey === key) return;
      const source = state.byCoordId.get(sourceKey);
      const target = state.byCoordId.get(key);
      if (source?.is_filing === false || target?.is_filing === false) {
        if (source && target) moveMapCoordinate(source, target, zone).catch(fail);
        return;
      }
      const from = source?.coord || sourceKey;
      const address = target?.coord || key;
      const cards = spanCards();
      const span = cards.includes(from) ? { from: cards[0], through: cards.at(-1) } : { from, through: from };
      const name = span.through === span.from ? span.from : `${span.from}..${span.through}`;
      applyTree(`Move ${name}`, [{ tool: 'move_span', arguments: { ...span, [zone]: address } }]).catch(fail);
    });
  }

  async function moveMapCoordinate(source, target, zone) {
    const destination = { parent_coord_id: coordId(target), edge: zone === 'side_of' ? 'side' : 'direct' };
    if (zone === 'before') {
      if (!coordParent(target)) throw new Error('Choose a position below the root.');
      destination.parent_coord_id = coordParent(target);
      destination.edge = target.edge;
      if (target.edge === 'side') destination.before_coord_id = coordId(target);
    }
    const answer = await connWrite(`Move ${source.coord}`, 'move_coordinate', {
      coord_id: coordId(source), destination, mode: 'alone',
    });
    if (answer) openStation(coordId(source));
  }

  /**
   * Insert a new Card in the open Card's place: confirm the renumbering first (the open Card and
   * its successors move down one place, and it becomes the new Card's Direct successor), then write
   * the new Card. Its Links name today's addresses and follow the move.
   */
  async function insertCard() {
    if (notInPortable('Inserting a Card')) return;
    const card = state.card;
    if (!card) throw new Error('ins needs a Card; use go <target> first');
    if (card.context !== 'regular') throw new Error('cannot insert before a tree root; insert before its Direct successor instead');
    gateWrite(card, 'insert');
    const plan = await api('insert', { before: card.address, text: '# (new card)\n' });
    const ok = await confirmPlan(`Insert before ${card.address}`, plan.lines, plan.confirm);
    if (!ok) return;
    const inModel = card.type === 'model';
    const address = await openEditor({
      heading: `New card in the place of ${card.address} (it moves down)`,
      initial: '# \n\n\n<!-- zt:reverse-links -->\n',
      cardType: inModel ? 'model' : 'idea',
      facet: inModel && card.facet ? '推导' : '',
      emphasis: inModel && card.facet ? 'aside' : '',
      save: (text, _bibtex, type, facet, emphasis, _level, term) => api('insert', {
        before: card.address, text, confirm: plan.confirm,
        type: type || undefined, facet: facet || undefined, emphasis: emphasis || undefined,
        term: ZtDraft.termField(type, term, 'create'),
      }).then(keep),
    });
    if (address) await afterChange(address, `inserted ${address}`);
  }

  // The GUI runs inside the zt service, so closing a window stops nothing; `zt down` does.
  async function quit() {
    await spreads.flush();
    window.close();
    // A browser tab the page did not open may refuse to close.
    toast(PORTABLE ? 'Close this tab to leave.' : 'Close this tab to leave; the GUI keeps running until `zt down`.');
  }

  // ----------------------------------------------------------- command bar
  function installCommandBar() {
    const input = $('#command-input');
    const menu = $('#command-menu');
    let items = [];
    let selected = 0;

    const goMatches = new Map();
    const goQuery = () => input.value.trimStart().match(/^go\s+(\S*)$/)?.[1];
    const searchGo = debounce(async (query) => {
      const current = () => goQuery() === query && document.activeElement === input
        && ZtFeatures.allows(state.features, 'search');
      if (!current()) return;
      try {
        const { results } = await plainSearch(query);
        if (!current()) return;
        lruSet(goMatches, `${state.revision}:${query}`, results, 16);
        render();
      } catch { /* the command can still resolve an exact address */ }
    }, 120);
    const suggestions = () => {
      const value = input.value;
      const trimmed = value.trimStart();
      const list = [];
      const goMatch = trimmed.match(/^go\s+(\S*)$/);
      const mvMatch = trimmed.match(/^mv\s+(\S*)$/);
      if (goMatch) {
        const typed = goMatch[1];
        const query = typed.toLowerCase();
        const remote = lruGet(goMatches, `${state.revision}:${typed}`);
        if (typed && !remote && ZtFeatures.allows(state.features, 'search')) searchGo(typed);
        const seen = new Set();
        const add = (node) => {
          seen.add(node.address);
          list.push({ syntax: node.address, desc: node.title || '(untitled)', run: `go ${node.address}`, group: 'Cards' });
        };
        for (const node of localNodes()) {
          if (list.length >= 9) break;
          if (!seen.has(node.address) && (node.address.toLowerCase().startsWith(query)
            || (query && (node.title || '').toLowerCase().includes(query)))) add(node);
        }
        for (const node of remote || []) {
          if (list.length >= 9) break;
          if (!seen.has(node.address)) add(node);
        }
      } else if (!mvMatch) {
        const word = trimmed.split(/\s/)[0] || '';
        for (const [syntax, desc, scope] of COMMANDS) {
          if (!offered(syntax, scope)) continue;
          const name = syntax.split(' ')[0];
          if (!word || name.startsWith(word)) {
            const takesArg = syntax.includes('<');
            // S05 (#128): a write the open Card's Lock state refuses stays listed, marked and
            // explained; choosing it shows why and offers the tree's lock panel.
            const write = ZtLock.COMMAND_WRITES[name];
            const subject = actionSubject();
            const stationWrite = subject.connection && stationCommands.has(name);
            const gate = write && subject.card && !stationWrite ? ZtLock.writeGate(subject.card, write, effectiveLocks()) : null;
            const gated = gate && !gate.allowed ? gate : null;
            list.push({
              syntax, desc: gated ? `unavailable — ${gated.short}` : desc, gated: gated ? gated.why : null, gate: gated, group: 'Commands',
              fill: takesArg && !trimmed.includes(' ') && !gated ? name + ' ' : null, run: takesArg && !gated ? null : name,
            });
          }
        }
        if (ZtFeatures.allows(state.features, 'search') && trimmed && !list.some((item) => item.syntax.split(' ')[0] === word) && trimmed.length > 1) {
          list.push({ syntax: `search “${trimmed}”`, desc: 'find cards by text', group: 'Search', search: trimmed });
        }
      }
      return list;
    };

    const render = () => {
      items = suggestions();
      if (!items.length || document.activeElement !== input) { menu.hidden = true; return; }
      selected = Math.min(selected, items.length - 1);
      let lastGroup = null;
      const nodes = [];
      items.forEach((item, index) => {
        if (item.group !== lastGroup) { nodes.push(h('div', { class: 'group', text: item.group })); lastGroup = item.group; }
        nodes.push(h('button', {
          class: (index === selected ? 'on' : '') + (item.gated ? ' gated' : ''), role: 'option',
          title: item.gated, 'aria-disabled': item.gated ? 'true' : null,
          onmousedown: (event) => { event.preventDefault(); choose(item); },
        }, h('span', { class: 'syntax', text: item.syntax }), h('span', { class: 'desc', text: item.desc })));
      });
      menu.replaceChildren(...nodes);
      menu.hidden = false;
    };

    const execute = (line) => {
      input.value = '';
      menu.hidden = true;
      input.blur();
      Promise.resolve().then(() => runCommand(line)).catch(fail);
    };

    const choose = (item) => {
      if (item.gate) {
        // A gated write says why at once, whatever arguments it would take.
        input.value = '';
        menu.hidden = true;
        input.blur();
        fail(Object.assign(new Error(item.gate.why), { gate: item.gate }));
        return;
      }
      if (item.search !== undefined) {
        input.value = '';
        menu.hidden = true;
        input.blur();
        finder.open(item.search);
        return;
      }
      if (item.fill) { input.value = item.fill; selected = 0; render(); return; }
      execute(item.run || input.value);
    };

    input.addEventListener('input', () => { selected = 0; render(); });
    input.addEventListener('focus', render);
    input.addEventListener('blur', () => setTimeout(() => { menu.hidden = true; }, 100));
    input.addEventListener('keydown', (event) => {
      if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
        event.preventDefault();
        if (!items.length) return;
        selected = (selected + (event.key === 'ArrowDown' ? 1 : items.length - 1)) % items.length;
        render();
      } else if (event.key === 'Tab' && items.length) {
        event.preventDefault();
        const item = items[selected];
        input.value = item.fill || item.run || input.value;
        render();
      } else if (event.key === 'Enter') {
        event.preventDefault();
        const typed = input.value.trim();
        const item = items[selected];
        const word = typed.split(/\s+/)[0];
        const exact = COMMANDS.some(([syntax]) => syntax.split(' ')[0] === word);
        if (typed && (exact || !item)) execute(typed);
        else if (item) choose(item);
      } else if (event.key === 'Escape') {
        input.value = '';
        input.blur();
      }
    });
  }

  // ------------------------------------------------------------- keyboard
  function installKeys() {
    document.addEventListener('keydown', (event) => {
      if (state.editing || finder.isOpen) return;
      // The study desk takes the keys while it lies open.
      if (study.isOpen()) { study.key(event); return; }
      // A key of a reader feature the service has off (`/`, Ctrl+K, `r`) does nothing (S28, #121).
      if (!ZtFeatures.allows(state.features, ZtFeatures.forKey(event.key, event.ctrlKey || event.metaKey))) return;
      const subject = actionSubject();
      const card = subject.card;
      const occurrence = subject.station;
      // Ctrl+K searches from anywhere, as in most desktop apps.
      if ((event.ctrlKey || event.metaKey) && !event.altKey && event.key.toLowerCase() === 'k') {
        event.preventDefault();
        finder.open();
        return;
      }
      // Ctrl+C with nothing selected copies the open Card's address, as a file browser copies the
      // item in focus; a selection and a field keep the ordinary copy.
      if ((event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey && event.key.toLowerCase() === 'c') {
        const selection = getSelection();
        const reading = subject.kind === 'coordinate' ? occurrence.coord : card?.address;
        if (!reading || isTyping(event.target) || (selection && !selection.isCollapsed && String(selection).trim())) return;
        event.preventDefault();
        copyAddress(reading).catch(fail);
        return;
      }
      // Alt+← / Alt+→ step back and forward, as in a file browser.
      if (event.altKey && !event.ctrlKey && !event.metaKey && (event.key === 'ArrowLeft' || event.key === 'ArrowRight')) {
        if (isTyping(event.target)) return;
        event.preventDefault();
        if (event.key === 'ArrowLeft') nav.back(); else nav.forward();
        return;
      }
      // Alt+↑ / Alt+↓ move the open card one place among its siblings (S7, #235).
      if (event.altKey && !event.ctrlKey && !event.metaKey && (event.key === 'ArrowUp' || event.key === 'ArrowDown')) {
        if (isTyping(event.target) || card?.context !== 'regular' || subject.connection || occurrence?.is_filing === false) return;
        event.preventDefault();
        stepCard(event.key === 'ArrowUp' ? -1 : 1).catch(fail);
        return;
      }
      if (isTyping(event.target) || event.ctrlKey || event.metaKey || event.altKey) return;
      const run = (fn) => { event.preventDefault(); Promise.resolve().then(fn).catch(fail); };
      // Arrows walk the Coordinate structure, including repeated occurrences of the same Card.
      if (occurrence && ['u', 'ArrowUp', 'ArrowLeft', 'ArrowDown', 'ArrowRight'].includes(event.key)) {
        const id = coordId(occurrence);
        const down = event.key === 'ArrowDown', right = event.key === 'ArrowRight';
        const nextId = down ? state.outline?.directOf?.get(id)
          : right ? state.outline?.sidesOf?.get(id)?.[0] : coordParent(occurrence);
        const next = state.byCoordId.get(nextId);
        if (next) return run(() => openStation(coordId(next)));
        if (subject.connection || down || right) return;
      }
      if (subject.connection) {
        const s = occurrence;
        // The keys do what the station's buttons do, under the same permission.
        const editHost = canEditCoordinate(s);
        switch (event.key) {
          case 'n': return editHost ? run(() => runCommand('n')) : undefined;
          case 'b': return editHost && s.edge !== 'root' ? run(() => runCommand('b')) : undefined;
          case 'm': return editHost && s.edge !== 'root' ? run(() => moveStation(s)) : undefined;
          case 'Delete': return editHost && s.edge !== 'root' && !(s.is_filing ?? s.origin === 'native') ? run(() => runCommand('del')) : undefined;
          case 'e': return card && s.can_edit_card ? run(() => runCommand('e')) : undefined;
          case 'i': case 'Tab': return undefined;
          default: break;
        }
      }
      // These shortcuts operate on the Filing Coordinate's tree.
      if (occurrence?.is_filing === false && ['m', 'i', 'Delete'].includes(event.key)) return;
      switch (event.key) {
        case ':': return run(() => $('#command-input').focus());
        case '/': return run(() => finder.open());
        case 'Backspace': return run(() => nav.back());
        case 'g': return run(() => { const input = $('#command-input'); input.value = 'go '; input.focus(); input.dispatchEvent(new Event('input')); });
        case 'n': return run(() => runCommand('n'));
        case 'b': return run(() => runCommand('b'));
        case 'c': return subject.kind === 'coordinate' ? run(() => copyAddress(occurrence.coord)) : card ? run(() => copyAddress(card.address)) : undefined;
        case 'e': return run(() => runCommand('e'));
        case 'r': return card && card.workspace === 'agent' ? run(replyTo) : undefined;
        case 't': return run(() => newCard('topic', ''));
        case 'l': return run(() => newLiterature());
        case 'm': return card ? run(() => moveCard()) : undefined;
        // Tab indents the open card (or its marked span) under the card before it; Shift+Tab outdents.
        case 'Tab': return card && card.context === 'regular' && occurrence?.is_filing !== false && !(event.target && event.target.closest && event.target.closest('button, a, [role="button"], [tabindex]')) ? run(() => outline(event.shiftKey ? 'outdent' : 'indent')) : undefined;
        case 'i': return card && card.context === 'regular' ? run(insertCard) : undefined;
        case 'Delete': return card ? run(deleteCard) : undefined;
        case 'u': case 'ArrowUp': case 'ArrowLeft':
          return card ? run(() => go(card.parent ? card.parent.address : null)) : undefined;
        case 'ArrowDown': return card?.direct ? run(() => go(card.direct.address)) : undefined;
        case 'ArrowRight': return card?.sides.length ? run(() => go(card.sides[0].address)) : undefined;
        case 'v': return run(() => setMode(MODES[(MODES.indexOf(state.mode) + 1) % MODES.length]));
        case 'p': case 'P':
          if (!card) return undefined;
          return run(() => (event.shiftKey ? spreadAround(card.address) : toggleTable(card.address)));
        case 'w': return run(() => setWorkspace(state.workspace === 'agent' ? 'human' : 'agent', { toRoot: true }));
        case 'y': return spreads.previewing() ? run(keepAskSpread) : undefined;
        case 'f': return run(() => fitView());
        case 'x': return onMap() ? run(() => setExpandAll(!state.expandAll)) : undefined;
        case '?': return run(showHelp);
        case 's': return isStudied(card) ? run(() => study.open(card.address, undefined, { via: card.model?.head?.address })) : undefined;
        case 'Escape': return run(() => (spreads.previewing() ? cancelAskSpread() : pullout.node ? dropBack() : openRail(false)));
        default: return undefined;
      }
    });
  }

  // ---------------------------------------------------------------- theme
  function installTheme() {
    const saved = store.get('zt-theme');
    if (saved === 'light' || saved === 'dark') document.documentElement.dataset.theme = saved;
    $('#theme-toggle').addEventListener('click', () => {
      const current = document.documentElement.dataset.theme
        || (matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light');
      const next = current === 'dark' ? 'light' : 'dark';
      document.documentElement.dataset.theme = next;
      store.set('zt-theme', next);
      sky.draw();
      wireCharts(document);
    });
  }

  // ------------------------------------------------------------- service
  // The GUI lives inside the zt service. When the service goes down this window goes too,
  // unless the writing desk holds text: then it says so and keeps the text. When a service
  // is up again it answers with a new token, which the page takes up.
  const service = { down: false, notice: null };

  let heartbeatFlight;
  function heartbeat() {
    return heartbeatFlight ??= pingService().finally(() => { heartbeatFlight = null; });
  }

  async function pingService() {
    let response;
    try {
      response = await fetch('/api/ping', { headers: { 'X-ZT-Token': TOKEN }, cache: 'no-store' });
    } catch {
      serviceDown();
      return;
    }
    if (response.status !== 403 && !service.down) return;
    if (!state.editing) { location.reload(); return; }
    try {
      const page = await (await fetch('/', { cache: 'no-store' })).text();
      const token = new DOMParser().parseFromString(page, 'text/html')
        .querySelector('meta[name="zt-token"]');
      if (token) TOKEN = token.content;
    } catch { return; }
    service.down = false;
    if (service.notice) service.notice.remove();
    service.notice = null;
    toast('The zt service is up again; you can save.');
  }

  function serviceDown() {
    if (service.down) return;
    service.down = true;
    if (!state.editing) window.close();
    service.notice = state.editing
      ? h('div', { class: 'service-down', role: 'alert',
        text: 'The zt service stopped. Your text is kept here: copy it, or save once `zt up` brings the service back.' })
      : h('div', { class: 'stopped' }, h('div', {},
        h('h2', { text: 'zt service stopped' }),
        h('p', { text: 'The GUI goes down with the service. This page comes back when `zt up` starts it again.' })));
    document.body.append(service.notice);
  }

  // ------------------------------------------------------------- features
  // S28 (#121): `zt config set gui_search|gui_ask|gui_reply off` turns one reader feature off. The
  // page takes the states from every overview read and removes that feature's controls whole, so
  // nothing stands empty where they were; Cards, the Map and the Table stay as they are.
  const COMMAND_PLACEHOLDER = $('#command-input').getAttribute('placeholder') || '';

  /** Show only the controls of the features that are on. */
  function paintFeatures() {
    const on = (feature) => ZtFeatures.allows(state.features, feature);
    $('#search-open').closest('.rail-search').hidden = !on('search');
    $('#ask-open').hidden = !on('ask');
    $('#command-input').setAttribute('placeholder', on('search') ? COMMAND_PLACEHOLDER : COMMAND_PLACEHOLDER.replace(/\s*— or search$/, ''));
  }

  /** Take the feature states of one overview answer; repaint only when a switch moved. */
  function applyFeatures(overview) {
    const next = ZtFeatures.read(overview);
    if (!ZtFeatures.changed(state.features, next)) return;
    const replyMoved = state.features.reply !== next.reply;
    state.features = next;
    paintFeatures();
    if (!next.search && finder.isOpen) finder.close();
    if (replyMoved && state.card && actionSubject().kind !== 'pending') { paintReader(); paintDistant(); }
  }

  // ------------------------------------------------------------------ boot
  function overviewContentMoved(overview) {
    return overviewContentRevision(overview) !== state.contentRevision
      || (overview.content_revision == null && overview.fingerprint !== state.fingerprint);
  }

  const archiveIdOf = (value) => value?.archive_id ?? value?.archive_identity?.id;

  function archiveResetMoved(value) {
    const archiveId = archiveIdOf(value);
    return (value?.reset_gen != null && state.resetGen != null && value.reset_gen !== state.resetGen)
      || (archiveId != null && state.archiveId != null && archiveId !== state.archiveId);
  }

  function needsAppearanceBindings(overview) {
    return !PORTABLE && overview.appearance_writes != null
      && (!appearance.bindingsComplete || appearance.bindingResetGen !== state.resetGen
        || overview.appearance_writes > (appearance.appearanceWrites ?? -1) || appearance.needsSync);
  }

  function resetArchiveView(resetGen) {
    invalidateArchiveReads();
    spreads.reset();
    renderedCards.clear();
    appearanceResetGeneration++;
    Object.assign(appearance, { revision: null, appearanceWrites: null, bindingsComplete: false, bindingResetGen: null,
      definitionBaseline: null, libraryRevision: null, needsSync: false });
    appearance.definitions.clear();
    appearance.definitionRevisions.clear();
    appearance.cardBindings.clear();
    appearance.treeBindings.clear();
    appearance.deleted.clear();
    sealTemplates.clear();
    state.treeMeta.clear();
    state.locks = null;
    locksGeneration++;
    state.connListing = null;
    state.overviewTreesById.clear();
    state.overviewRoots.clear();
    state.connectionTreesById.clear();
    state.subtreesByParentId.clear();
    state.subtreeCountsByParentId.clear();
    deletedTrees.clear();
    lastRailKey = connectionRailKey = subtreeSwitcherSignature = null;
    lastRailInputs = connectionRailInputs = subtreeSwitcherInputs = null;
    Object.assign(state, { resetGen, archiveId: null, overview: null, revision: null, contentRevision: null, appearanceWrites: null,
      spreadWrites: null, spreadsNeedsSync: true });
  }

  let polling = false;
  async function watchForChanges() {
    if (PORTABLE || document.hidden || state.editing || polling) return;
    polling = true;
    try {
      const generation = archiveReadGeneration;
      const overview = await api('overview');
      if (generation === archiveReadGeneration) await updateFromOverview(overview);
    } catch { /* The service may be restarting. */ }
    finally { polling = false; }
  }

  async function syncSpreadsIfNeeded(overview) {
    const writes = overview.spread_writes ?? 0;
    if (!state.spreadsNeedsSync && writes <= (state.spreadWrites ?? -1)) return;
    const generation = archiveReadGeneration;
    await spreads.flush().catch((error) => {
      if (error.code === 'spread_conflict') fail(error);
      else warnBackgroundRead('Could not save pending Spread edits during refresh.', error);
    });
    if (generation !== archiveReadGeneration) return;
    const stamp = spreads.stamp();
    const remote = await api('spreads').catch((error) => {
      if (generation === archiveReadGeneration) takeRemoteSpreads(null, stamp, writes);
      throw error;
    });
    if (generation !== archiveReadGeneration) return;
    const changed = takeRemoteSpreads(remote, stamp, writes);
    if (state.spreadsNeedsSync) return;
    hydrateSpreads(true);
    if (!changed) return;
    renderTableCount();
    if (!state.navigation?.pending) {
      if (state.mode === 'table') renderStage();
      if (state.card) paintReader();
    }
  }

  async function boot() {
    installTheme();
    // The window is a desk, never a scrolling page: a scroll that reaches the document itself (an
    // element brought into view, a hidden overflow) is put back at once, so the top bar stays (GUI-12).
    window.addEventListener('scroll', () => { if (window.scrollX || window.scrollY) window.scrollTo(0, 0); }, { passive: true });
    installSteadyHand();
    installPanZoom();
    installCommandBar();
    installKeys();
    for (const button of document.querySelectorAll('.seg [data-mode]')) {
      button.addEventListener('click', () => setMode(button.dataset.mode));
    }
    setMode(state.mode);
    $('#rail-toggle').addEventListener('click', () => openRail());
    $('#lens-toggle').addEventListener('click', () => setExpandAll(!state.expandAll));
    $('#term-toggle').addEventListener('click', () => setTermEdges(!state.termEdges));
    $('#cross-toggle').addEventListener('click', () => setCrossEdges(!state.crossEdges));
    $('#cross-source').addEventListener('keydown', (event) => event.stopPropagation());
    $('#cross-source').addEventListener('change', (event) => {
      state.crossSourceTreeId = event.currentTarget.value || null;
      map.repaintCrossings();
    });
    $('#spread-pick').addEventListener('click', () => showSpreads());
    $('#file-spread').addEventListener('click', () => fileSpread().catch(fail));
    $('#tree-spread').addEventListener('click', () => treeFromTable().catch(fail));
    $('#subtree-spread').addEventListener('click', (event) => addTableToSubtree(event.currentTarget));
    $('#create-pick').addEventListener('click', (event) => openCreateMenu(event.currentTarget));
    $('#ask-open').addEventListener('click', () => askBox('').catch(fail));
    $('#ask-keep').addEventListener('click', () => keepAskSpread().catch(fail));
    $('#ask-cancel').addEventListener('click', () => cancelAskSpread());
    for (const button of document.querySelectorAll('[data-arrange]')) {
      button.addEventListener('click', () => tableView.arrange(button.dataset.arrange));
    }
    $('#quit').addEventListener('click', () => quit().catch(fail));
    $('#broken-pill').addEventListener('click', () => showBroken().catch(fail));
    $('#lock-pill').addEventListener('click', () => lockPanel().catch(fail));
    $('#locks-open').addEventListener('click', () => lockPanel().catch(fail));
    $('#search-open').addEventListener('click', () => finder.open());
    nav.install();
    for (const button of document.querySelectorAll('[data-action]')) {
      button.addEventListener('click', () => (button.dataset.action === 'new-topic' ? newCard('topic', '')
        : button.dataset.action === 'new-connection' ? newConnectionTree() : newLiterature()).catch(fail));
    }
    $('#connection-filter').addEventListener('input', () => { if (state.overview) renderRail(); });
    $('#literature-filter').addEventListener('input', () => renderRail());
    for (const input of ['#literature-filter', '#connection-filter']) $(input).addEventListener('keydown', (event) => event.stopPropagation());
    window.addEventListener('hashchange', route);
    window.addEventListener('resize', debounce(() => renderStage(), 120));
    window.addEventListener('focus', () => watchForChanges());
    setInterval(watchForChanges, 4000);
    setInterval(heartbeat, 2000);
    try {
      const overviewRead = api('overview');
      if (/^#\/(card|place|conn)\//.test(location.hash)) route();
      await refresh(await overviewRead);
      if (!state.navigation || (!state.navigation.pending && state.routeHash !== location.hash)) route();
    } catch (error) {
      fail(error);
    }
  }

  (PORTABLE ? PORTABLE.ready : Promise.resolve()).then(boot);
})();
