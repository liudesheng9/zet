// node --test sync.test.mjs
// End-to-end tests for batched sync.mjs, sides.mjs --prune, idempotency, wrongPlaces === 0,
// and the pre-flight slow-trap guard against isolated temporary SQLite archives.
import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import path from 'node:path'
import os from 'node:os'
import { spawnSync, spawn } from 'node:child_process'
import { fileURLToPath } from 'node:url'
import { DatabaseSync } from 'node:sqlite'

const __dirname = path.dirname(fileURLToPath(import.meta.url))

function findZtExe() {
  if (process.env.ZT_TEST_EXE && fs.existsSync(process.env.ZT_TEST_EXE)) return process.env.ZT_TEST_EXE
  const candidates = [
    'D:/zt-target/release/zt.exe',
    'D:/zt-target/debug/zt.exe',
    path.resolve(__dirname, '../../../target/release/zt.exe'),
    path.resolve(__dirname, '../../../target/debug/zt.exe'),
  ]
  for (const c of candidates) if (fs.existsSync(c)) return c
  throw new Error('Could not find built zt.exe; build with cargo build --bin zt first')
}

async function setupIsolatedBox(ztSourceExe) {
  const box = fs.mkdtempSync(path.join(os.tmpdir(), 'zt-sync-test-'))
  const configDir = path.join(box, 'config')
  const archiveRoot = path.join(box, 'archive')
  const digestRoot = path.join(box, 'digest')
  fs.mkdirSync(configDir, { recursive: true })
  fs.mkdirSync(archiveRoot, { recursive: true })
  fs.mkdirSync(digestRoot, { recursive: true })
  const ztExe = path.join(box, 'zt.exe')
  fs.copyFileSync(ztSourceExe, ztExe)
  const env = {
    ...process.env,
    ZT_CONFIG_DIR: configDir,
    ZT_ARCHIVE_DB: path.join(archiveRoot, 'zt.sqlite3'),
    ZT_DIGEST_ROOT: digestRoot,
    ZT_EXE: ztExe,
    ZT_GUI_PORT: '0',
  }
  const runZt = (...a) => {
    const r = spawnSync(ztExe, a, { env, encoding: 'utf8' })
    if (r.status !== 0) throw new Error(`zt ${a.join(' ')} failed: ${r.stderr}\n${r.stdout}`)
    return r.stdout
  }
  runZt('config', 'set', 'archive_root', archiveRoot)
  runZt('up')
  return {
    box,
    env,
    ztExe,
    archiveDb: path.join(archiveRoot, 'zt.sqlite3'),
    digestRoot,
    cleanup() {
      try { spawnSync(ztExe, ['down'], { env, encoding: 'utf8' }) } catch {}
      try { fs.rmSync(box, { recursive: true, force: true, maxRetries: 20, retryDelay: 100 }) } catch {}
    },
  }
}

async function mcpSession(ztExe, env) {
  const proc = spawn(ztExe, ['mcp'], { env, stdio: ['pipe', 'pipe', 'inherit'] })
  let buf = ''
  const waiting = new Map()
  let next = 1
  proc.stdout.setEncoding('utf8')
  proc.stdout.on('data', (d) => {
    buf += d
    let i
    while ((i = buf.indexOf('\n')) >= 0) {
      const line = buf.slice(0, i).trim()
      buf = buf.slice(i + 1)
      if (!line) continue
      const msg = JSON.parse(line)
      if (msg.id && waiting.has(msg.id)) { waiting.get(msg.id)(msg); waiting.delete(msg.id) }
    }
  })
  const rpc = (method, params) => new Promise((res) => {
    const id = next++
    waiting.set(id, res)
    proc.stdin.write(JSON.stringify({ jsonrpc: '2.0', id, method, params }) + '\n')
  })
  await rpc('initialize', { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 'sync-test', version: '1' } })
  proc.stdin.write(JSON.stringify({ jsonrpc: '2.0', method: 'notifications/initialized' }) + '\n')
  return {
    async call(name, a) {
      const msg = await rpc('tools/call', { name, arguments: a })
      const text = (msg.result?.content || []).map((c) => c.text).join('')
      const value = JSON.parse(text)
      if (msg.error || msg.result?.isError) throw new Error(`${name}: ${text}`)
      return value
    },
    close() { proc.stdin.end() },
  }
}

function runScript(script, args, env) {
  const r = spawnSync(process.execPath, [path.join(__dirname, script), ...args], { env, encoding: 'utf8' })
  return r
}

test('batched sync.mjs handles edits, creates, moves, reorders, cross-tree detaches+deletes, idempotency, and re-syncs cleanly', async () => {
  const box = await setupIsolatedBox(findZtExe())
  try {
    const key = 'SyncTest2026'
    const mcp = await mcpSession(box.ztExe, box.env)
    await mcp.call('create_literature', {
      bibtex: `@book{${key},\n  title = {Sync Test Book},\n  year = {2026}\n}`,
      body: '原书文档：[中英对照 Markdown](scholar:1)',
    })
    await mcp.call('create_successor', { at: key, title: '第一章笔记', body: '笔记一。' })
    mcp.close()

    const workV1 = path.join(box.digestRoot, key, 'subtree-original')
    const workV2 = path.join(box.digestRoot, key, 'subtree-original-v2')
    const workV3 = path.join(box.digestRoot, key, 'subtree-original-v3')
    fs.mkdirSync(workV1, { recursive: true })
    fs.mkdirSync(workV2, { recursive: true })
    fs.mkdirSync(workV3, { recursive: true })

    const spec = {
      title: { en: 'Sync Test Book', zh: '同步测试书' },
      divisions: [{ key: 'c1', kind: 'chapter', n: 1, from: 1, to: 1000 }],
    }
    const config = { sourceId: 1, rootTitle: 'Sync Test Book' }
    const planV1 = [
      { id: 'n1', parent: 'ROOT', edge: 'direct', kind: 'chapter', title: '第 1 章 测试', body: '**Ch 1**\n\n**第 1 章**', from: 1, to: 4 },
      { id: 'n2', parent: 'n1', edge: 'direct', kind: 'p', title: '1·1 第一段', body: 'First paragraph$^{1}$.\n\n第一段$^{1}$。', from: 5, to: 8 },
      { id: 'n3', parent: 'n2', edge: 'side', kind: 'note', title: '注 1', body: 'Note one.\n\n注一。', from: 9, to: 12 },
      { id: 'n4', parent: 'n2', edge: 'side', kind: 'note', title: '注 2', body: 'Note two.\n\n注二。', from: 13, to: 16 },
      { id: 'n5', parent: 'n2', edge: 'direct', kind: 'p', title: '1·2 第二段', body: 'The second paragraph describes the irrigation canals along the Nile valley in detail and contains a small typo to fix.\n\n第二段详细描述了尼罗河谷的灌溉运河系统，其中包含一处需要修正的文字错误。', from: 17, to: 20 },
      { id: 'n6', parent: 'n5', edge: 'direct', kind: 'p', title: '1·3 第三段', body: 'Third paragraph to delete.\n\n第三段待删除。', from: 21, to: 24 },
      { id: 'n7', parent: 'n6', edge: 'direct', kind: 'p', title: '1·4 第四段', body: 'Fourth paragraph moves up.\n\n第四段向上移动。', from: 25, to: 28 },
    ]
    fs.writeFileSync(path.join(workV1, 'config.json'), JSON.stringify(config))
    fs.writeFileSync(path.join(workV1, 'divisions.json'), JSON.stringify(spec))
    fs.writeFileSync(path.join(workV1, 'plan.json'), JSON.stringify(planV1))
    fs.writeFileSync(path.join(workV1, 'links.json'), JSON.stringify({ [`${key}/1`]: ['n2', 'n6'] }))

    const wr = runScript('write.mjs', [key, '--work', workV1], box.env)
    assert.equal(wr.status, 0, wr.stderr + wr.stdout)
    const sr = runScript('sides.mjs', [key, '--work', workV1], box.env)
    assert.equal(sr.status, 0, sr.stderr + sr.stdout)

    // v2:
    // - n1 unchanged
    // - n2 unchanged
    // - n3 & n4 swapped (reorder)
    // - n5 edited (CJK + quotes + TeX)
    // - n6 deleted (while mounted as Secondary Coordinate under TestBook/1!)
    // - n7 moved under n5 (edge: direct)
    // - n8 & n9 created (parent n8 -> child n9 inside the same batch!)
    const planV2 = [
      planV1[0],
      planV1[1],
      { ...planV1[3], id: 'n4_v2' }, // swapped before n3_v2
      { ...planV1[2], id: 'n3_v2' },
      { ...planV1[4], id: 'n5_v2', title: '1·2 第二段', body: 'The second paragraph describes the irrigation canals along the Nile valley in detail and fixes "quotes" and $\\alpha$.\n\n第二段详细描述了尼罗河谷的灌溉运河系统，其中修正了“引号”与 $\\alpha$。' },
      { ...planV1[6], id: 'n7_v2', parent: 'n5_v2' },
      { id: 'n8', parent: 'n7_v2', edge: 'direct', kind: 'p', title: '1·5 新增段', body: 'Newly created parent.\n\n新增父段落。', from: 29, to: 32 },
      { id: 'n9', parent: 'n8', edge: 'side', kind: 'note', title: '新注 1', body: 'Note on newly created parent.\n\n新增父段落的注。', from: 33, to: 36 },
    ]
    fs.writeFileSync(path.join(workV2, 'plan.json'), JSON.stringify(planV2))

    // Dry run first
    const dry = runScript('sync.mjs', [key, '--work', workV1, '--to', workV2, '--dry'], box.env)
    assert.equal(dry.status, 0, dry.stderr + dry.stdout)
    const dryOut = JSON.parse(dry.stdout.trim().split('\n').at(-1))
    assert.equal(dryOut.edits, 1)
    assert.equal(dryOut.created, 2)
    assert.equal(dryOut.deleted, 1)
    assert.ok(typeof dryOut.estimatedWallSecondsBatched === 'number')
    assert.ok(typeof dryOut.estimatedWallSecondsSerial === 'number')

    // Real batched sync
    const run = runScript('sync.mjs', [key, '--work', workV1, '--to', workV2], box.env)
    assert.equal(run.status, 0, run.stderr + run.stdout)
    const out = JSON.parse(run.stdout.trim())
    assert.equal(out.edited, 1)
    assert.equal(out.created, 2)
    assert.ok(out.moved >= 1, `expected move for n7_v2: ${JSON.stringify(out)}`)
    assert.equal(out.reordered, 1)
    assert.equal(out.deleted, 1)
    assert.equal(out.wrongPlaces, 0)
    assert.deepEqual(out.faults, [])

    const stateV2 = JSON.parse(fs.readFileSync(path.join(workV2, 'state.json'), 'utf8'))
    assert.ok(stateV2.n8?.pid && stateV2.n9?.pid)
    assert.equal(stateV2.n9.coord.endsWith('|a'), true)

    // Idempotent re-run of the same sync
    const rerun = runScript('sync.mjs', [key, '--work', workV1, '--to', workV2], box.env)
    assert.equal(rerun.status, 0, rerun.stderr + rerun.stdout)
    const rerunOut = JSON.parse(rerun.stdout.trim())
    assert.equal(rerunOut.wrongPlaces, 0)
    assert.equal(rerunOut.moved, 0)
    assert.equal(rerunOut.reordered, 0)
    assert.equal(rerunOut.deleted, 0)
    assert.deepEqual(rerunOut.faults, [])

    // Subsequent sync v2 -> v3 editing the same node id pattern (proves runTag prevents op_key collision)
    const planV3 = planV2.map((n) => n.id === 'n5_v2' ? { ...n, body: n.body.replace('fixes', 'updates').replace('修正了', '更新了') } : n)
    fs.writeFileSync(path.join(workV3, 'plan.json'), JSON.stringify(planV3))
    const runV3 = runScript('sync.mjs', [key, '--work', workV2, '--to', workV3], box.env)
    assert.equal(runV3.status, 0, runV3.stderr + runV3.stdout)
    const outV3 = JSON.parse(runV3.stdout.trim())
    assert.equal(outV3.edited, 1)
    assert.equal(outV3.wrongPlaces, 0)
    assert.deepEqual(outV3.faults, [])

    // Verify sides.mjs --prune batched detach works cleanly when dropping n2 from TestBook/1
    fs.writeFileSync(path.join(workV2, 'links.json'), JSON.stringify({ [`${key}/1`]: [] }))
    const prune = runScript('sides.mjs', [key, '--work', workV2, '--prune'], box.env)
    assert.equal(prune.status, 0, prune.stderr + prune.stdout)
    const pruneOut = JSON.parse(prune.stdout.trim())
    assert.equal(pruneOut.pruned, 1)
    assert.deepEqual(pruneOut.faults, [])

    // Deep (>3-level) direct chain moved under a newly inserted parent must settle with wrongPlaces === 0
    const workV4 = path.join(box.digestRoot, key, 'subtree-original-v4')
    fs.mkdirSync(workV4, { recursive: true })
    const planV4 = [
      planV3[0],
      planV3[1],
      planV3[2],
      planV3[3],
      planV3[4],
      { id: 'n_ins', parent: 'n5_v2', edge: 'direct', kind: 'p', title: '1·2b 插入段', body: 'Inserted parent.\n\n插入父段。', from: 25, to: 26 },
      { ...planV3[5], id: 'n7_v4', parent: 'n_ins' },
      { ...planV3[6], id: 'n8_v4', parent: 'n7_v4' },
      { ...planV3[7], parent: 'n8_v4' },
      { id: 'n10', parent: 'n8_v4', edge: 'direct', kind: 'p', title: '1·6 新增段二', body: 'Depth 4.\n\n第四层。', from: 37, to: 40 },
      { id: 'n11', parent: 'n10', edge: 'direct', kind: 'p', title: '1·7 新增段三', body: 'Depth 5.\n\n第五层。', from: 41, to: 44 },
    ]
    fs.writeFileSync(path.join(workV4, 'plan.json'), JSON.stringify(planV4))
    const runV4 = runScript('sync.mjs', [key, '--work', workV3, '--to', workV4], box.env)
    assert.equal(runV4.status, 0, runV4.stderr + runV4.stdout)
    const outV4 = JSON.parse(runV4.stdout.trim())
    assert.equal(outV4.wrongPlaces, 0)
    assert.deepEqual(outV4.faults, [])

    // Re-sync v4 with an extra moved chain of 6+ existing direct nodes under a newly created root-level card
    const workV5 = path.join(box.digestRoot, key, 'subtree-original-v5')
    fs.mkdirSync(workV5, { recursive: true })
    const planV5 = [
      { id: 'n0', parent: 'ROOT', edge: 'direct', kind: 'chapter', title: '第 0 章 导言', body: '**Ch 0**\n\n**第 0 章**', from: 0, to: 0 },
      { ...planV4[0], id: 'n1_v5', parent: 'n0' },
      { ...planV4[1], id: 'n2_v5', parent: 'n1_v5' },
      { ...planV4[2], parent: 'n2_v5' },
      { ...planV4[3], parent: 'n2_v5' },
      { ...planV4[4], id: 'n5_v5', parent: 'n2_v5' },
      { ...planV4[5], id: 'n_ins_v5', parent: 'n5_v5' },
      { ...planV4[6], id: 'n7_v5', parent: 'n_ins_v5' },
      { ...planV4[7], id: 'n8_v5', parent: 'n7_v5' },
      { ...planV4[8], parent: 'n8_v5' },
      { ...planV4[9], id: 'n10_v5', parent: 'n8_v5' },
      { ...planV4[10], id: 'n11_v5', parent: 'n10_v5' },
    ]
    fs.writeFileSync(path.join(workV5, 'plan.json'), JSON.stringify(planV5))
    const runV5 = runScript('sync.mjs', [key, '--work', workV4, '--to', workV5], box.env)
    assert.equal(runV5.status, 0, runV5.stderr + runV5.stdout)
    const outV5 = JSON.parse(runV5.stdout.trim())
    assert.equal(outV5.wrongPlaces, 0)
    assert.deepEqual(outV5.faults, [])

    // Verify SQLite integrity
    const db = new DatabaseSync(box.archiveDb, { readOnly: true })
    assert.equal(db.prepare('PRAGMA integrity_check').get().integrity_check, 'ok')
    db.close()
  } finally {
    box.cleanup()
  }
})

test('slow-trap guard refuses >50 unbatched planned ops when zt lacks Connection apply_batch unless --allow-slow-serial is set', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'zt-slow-trap-'))
  try {
    const work = path.join(dir, 'old')
    const to = path.join(dir, 'new')
    const dbFile = path.join(dir, 'zt.sqlite3')
    fs.mkdirSync(work, { recursive: true })
    fs.mkdirSync(to, { recursive: true })

    // Create a minimal SQLite DB with 60 nodes whose parents differ from newN
    const db = new DatabaseSync(dbFile)
    db.exec(`
      CREATE TABLE coordinates (coord_id TEXT PRIMARY KEY, tree_id TEXT, host_workspace TEXT, card_id TEXT, parent_coord_id TEXT, edge TEXT, slot INTEGER, gloss TEXT);
      CREATE TABLE card_identity (card_id TEXT PRIMARY KEY, card_row INTEGER, owner_workspace TEXT, status TEXT, filing_coord_id TEXT, last_address TEXT, last_title TEXT);
      CREATE TABLE cards (row_id INTEGER PRIMARY KEY, location TEXT, citation_key TEXT, text TEXT);
    `)
    const oldN = [], newN = [], oldS = {}
    const rootPid = 'root-pid'
    db.prepare(`INSERT INTO coordinates VALUES (?, 't1', 'agent', 'c0', NULL, 'root', NULL, NULL)`).run(rootPid)
    for (let i = 1; i <= 60; i++) {
      const id = `n${i}`, pid = `pid-${i}`
      oldN.push({ id, parent: i === 1 ? 'ROOT' : `n${i - 1}`, edge: 'direct', kind: 'p', title: `T${i}`, body: `Body ${i}`, from: i, to: i })
      // Swap parent in newN so all 60 nodes register as moves
      newN.push({ id, parent: i === 1 ? 'ROOT' : (i === 2 ? 'n1' : `n${i - 2}`), edge: i % 2 === 0 ? 'side' : 'direct', kind: 'p', title: `T${i}`, body: `Body ${i}`, from: i, to: i })
      oldS[id] = { handle: `B~1#${i}`, pid, coord: `B~1/${i}` }
      db.prepare(`INSERT INTO coordinates VALUES (?, 't1', 'agent', ?, ?, 'direct', NULL, NULL)`).run(pid, `card-${i}`, i === 1 ? rootPid : `pid-${i - 1}`)
    }
    db.close()

    fs.writeFileSync(path.join(work, 'plan.json'), JSON.stringify(oldN))
    fs.writeFileSync(path.join(work, 'state.json'), JSON.stringify(oldS))
    fs.writeFileSync(path.join(work, 'subtree.json'), JSON.stringify({ tree: 'B~1', tree_id: 't1', root_placement_id: rootPid }))
    fs.writeFileSync(path.join(to, 'plan.json'), JSON.stringify(newN))

    // Fake zt MCP script that reports tools/list WITHOUT Connection apply_batch tools
    const fakeJs = path.join(dir, 'fake-zt.mjs')
    fs.writeFileSync(fakeJs, `
      import readline from 'node:readline'
      const rl = readline.createInterface({ input: process.stdin })
      rl.on('line', (line) => {
        if (!line.trim()) return
        const msg = JSON.parse(line)
        if (msg.method === 'initialize') {
          process.stdout.write(JSON.stringify({ jsonrpc: '2.0', id: msg.id, result: { protocolVersion: '2025-06-18', capabilities: {}, serverInfo: { name: 'zt', version: '0.80.0' } } }) + '\\n')
        } else if (msg.method === 'tools/list') {
          process.stdout.write(JSON.stringify({ jsonrpc: '2.0', id: msg.id, result: { tools: [{ name: 'apply_batch', inputSchema: { properties: { items: { items: { properties: { tool: { enum: ['edit_card', 'move_card'] } } } } } } }] } }) + '\\n')
        }
      })
    `)

    const env = { ...process.env, ZT_ARCHIVE_DB: dbFile, ZT_EXE: fakeJs }
    const blocked = runScript('sync.mjs', ['B', '--work', work, '--to', to], env)
    assert.equal(blocked.status, 3, `expected exit 3 slow-trap guard, got ${blocked.status}: ${blocked.stderr}`)
    assert.match(blocked.stderr, /SLOW-TRAP GUARD/)
  } finally {
    fs.rmSync(dir, { recursive: true, force: true })
  }
})
