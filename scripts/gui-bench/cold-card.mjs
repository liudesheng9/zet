#!/usr/bin/env node
// cold-card.mjs (#256): measure cold-after-edit and warm reads of a Term-linked Card and a Math
// unit part, with a ping beside each cold read. Builds its own test box (it refuses port 4717).
//
//   node scripts/gui-bench/cold-card.mjs --zt <zt.exe under test> --box <new empty folder>
//        [--port 48778] [--heads 748] [--rounds 3] [--bound-card 500] [--bound-ping 100]
//
// The box holds one Literature tree with --heads Term heads and two levels of Math citers.
// Each workload edits `bk/3` through the box's own `zt mcp` before timing the first read.
// Exits 1 above a bound. `zt down` runs at the end, and the box folder is left for inspection.

import { spawn, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

const args = {};
for (let i = 2; i < process.argv.length; i += 2) args[process.argv[i].replace(/^--/, '')] = process.argv[i + 1];
const zt = args.zt;
const box = args.box && path.resolve(args.box);
const port = Number(args.port || 48778);
const heads = Number(args.heads || 748);
const rounds = Number(args.rounds || 3);
const boundCard = Number(args['bound-card'] || 500);
const boundPing = Number(args['bound-ping'] || 100);
if (!zt || !box) throw new Error('--zt and --box are required');
if (port === 4717) throw new Error('port 4717 is the live box; use a test port');
if (!Number.isInteger(heads) || heads < 5) throw new Error('--heads must be an integer of at least 5');
if (!Number.isInteger(rounds) || rounds < 1) throw new Error('--rounds must be a positive integer');
if (fs.existsSync(box) && fs.readdirSync(box).length) throw new Error(`${box} is not empty`);

const config = path.join(box, 'config');
const archive = path.join(box, 'archive');
fs.mkdirSync(config, { recursive: true });
fs.mkdirSync(archive, { recursive: true });
fs.writeFileSync(path.join(config, 'config.toml'), `archive_root=${archive}\n`);
const env = { ...process.env, ZT_CONFIG_DIR: config, ZT_GUI_PORT: String(port) };
const run = (...argv) => spawnSync(zt, argv, { env, encoding: 'utf8' });

async function fill(mcp) {
  await mcp.call('create_literature', { bibtex: '@book{bk, title={B}}' });
  let table = '## 术语表\n\n| 术语 | 不用 | 意思 | 首次定义 |\n| --- | --- | --- | --- |\n';
  for (let n = 1; n <= heads; n++) table += `| 术语${n} | — | 意思${n} | §${n} |\n`;
  await mcp.call('create_successor', { at: 'bk', title: '术语表', type: 'term', body: table });
  const items = [];
  const create = (at, title, body, fields = {}) => {
    const id = `card-${items.length + 1}`;
    items.push({
      op_key: `cold-card/fixture/1/create/${id}`,
      client_ref: id,
      tool: 'create_successor',
      arguments: { at, title, body, ...fields },
    });
  };
  for (let n = 1; n <= heads; n++) {
    const term = `术语${n}`;
    create('bk/1', term, `${term}的定义。`, { kind: 'side', type: 'term', term });
  }
  create('bk/1', '用到术语的卡', '这里用到[[术语5@bk/1|e]]。');
  create('bk/2', '别处的卡', '第0版。');
  create('bk/3', '定义', '(H1) 条件。\n- (C1) 定义条款。', { type: 'model', form: 'definition' });
  create('bk/4', '例子', '满足 (H1)。', { kind: 'side', facet: '例子' });
  create('bk/4', '非例', '依赖 [[bk/4]]。不满足 (C1)。', { kind: 'side', facet: '非例' });
  for (let n = 5; n <= 20; n++) {
    const premise = n <= 12 ? 4 : n - 8;
    create(`bk/${n - 1}`, `定理 ${n}`, '定理陈述。', { type: 'model', form: 'theorem' });
    create(`bk/${n}`, '证明', `依赖 [[bk/${premise}]]。`, { kind: 'side', facet: '证明：第一步' });
  }
  for (let start = 0; start < items.length; start += 64) {
    await mcp.call('apply_batch', { items: items.slice(start, start + 64) });
  }
}

class Mcp {
  constructor() {
    this.proc = spawn(zt, ['mcp'], { env, stdio: ['pipe', 'pipe', 'pipe'], windowsHide: true });
    this.next = 1; this.pending = new Map(); this.buf = '';
    this.proc.stdout.setEncoding('utf8');
    this.proc.stdout.on('data', (d) => {
      this.buf += d;
      let nl;
      while ((nl = this.buf.indexOf('\n')) >= 0) {
        const line = this.buf.slice(0, nl).trim(); this.buf = this.buf.slice(nl + 1);
        if (!line) continue;
        const msg = JSON.parse(line);
        const p = this.pending.get(msg.id);
        if (p) { this.pending.delete(msg.id); msg.error ? p.reject(new Error(JSON.stringify(msg.error))) : p.resolve(msg.result); }
      }
    });
  }
  request(method, params) {
    const id = this.next++;
    return new Promise((resolve, reject) => { this.pending.set(id, { resolve, reject }); this.proc.stdin.write(JSON.stringify({ jsonrpc: '2.0', id, method, params }) + '\n'); });
  }
  async init() {
    await this.request('initialize', { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 'cold-card', version: '1.0.0' } });
    this.proc.stdin.write(JSON.stringify({ jsonrpc: '2.0', method: 'notifications/initialized', params: {} }) + '\n');
  }
  async call(name, a) {
    const result = await this.request('tools/call', { name, arguments: a });
    if (result.isError) throw new Error(`${name}: ${JSON.stringify(result.content)}`);
    return result;
  }
  close() { this.proc.stdin.end(); }
}

const base = `http://127.0.0.1:${port}`;
const workloads = { term: 'bk/2', math: 'bk/4|b' };
async function timed(url, token) {
  const start = performance.now();
  const response = await fetch(base + url, { headers: { 'X-ZT-Token': token } });
  const body = await response.text();
  return { ms: Math.round(performance.now() - start), status: response.status, body };
}

function checkCard(kind, at, response) {
  if (response.status !== 200) throw new Error(`read ${at} returned HTTP ${response.status}: ${response.body.slice(0, 300)}`);
  const card = JSON.parse(response.body);
  if (card.address !== at) throw new Error(`read ${at} returned ${card.address}`);
  if (kind === 'term' && !card.html?.includes('data-meaning="意思5"')) {
    throw new Error(`the Term link on ${at} has no meaning`);
  }
  if (kind === 'math' && (card.model?.head?.address !== 'bk/4' || card.model.math?.load !== 8)) {
    throw new Error(`the Math unit on ${at} did not report eight citers`);
  }
}

let exit = 0;
const up = run('up');
if (up.status !== 0) throw new Error(`zt up failed: ${up.stderr || up.stdout}`);
let mcp;
try {
  mcp = new Mcp();
  await mcp.init();
  await fill(mcp);
  const page = await (await fetch(base + '/')).text();
  const token = page.match(/name="zt-token" content="([0-9a-f]+)"/)[1];
  const baseline = await timed('/api/card?at=bk', token);
  if (baseline.status !== 200) throw new Error(`read bk returned HTTP ${baseline.status}`);
  const results = [];
  const worst = { card: 0, ping: 0 };
  let revision = 0;
  for (let round = 1; round <= rounds; round++) {
    const result = { round };
    for (const [kind, at] of Object.entries(workloads)) {
      const url = `/api/card?at=${encodeURIComponent(at)}`;
      await mcp.call('edit_card', { at: 'bk/3', text: `# 别处的卡\n\n第${++revision}版。\n` });
      const [cold, ping] = await Promise.all([
        timed(url, token),
        new Promise((resolve) => setTimeout(resolve, 20)).then(() => timed('/api/ping', token)),
      ]);
      checkCard(kind, at, cold);
      if (ping.status !== 200) throw new Error(`ping returned HTTP ${ping.status}`);
      const warm = await timed(url, token);
      checkCard(kind, at, warm);
      result[kind] = { cold: cold.ms, warm: warm.ms, ping: ping.ms };
      worst.card = Math.max(worst.card, cold.ms, warm.ms);
      worst.ping = Math.max(worst.ping, ping.ms);
    }
    results.push(result);
  }
  const ok = worst.card <= boundCard && worst.ping <= boundPing;
  console.log(JSON.stringify({ zt, heads, workloads, rounds: results, worst, bounds: { card: boundCard, ping: boundPing }, ok }));
  if (!ok) exit = 1;
} finally {
  mcp?.close();
  run('down');
}
process.exit(exit);
