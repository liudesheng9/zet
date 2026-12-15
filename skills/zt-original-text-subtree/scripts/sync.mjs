// Step 8 (after a source fix). Bring a written subtree in line with a new plan, in place: no rebuild,
// so the Cards that did not change keep their identity and their Side coordinates in the Literature tree.
// The new plan is made in a second work folder from the corrected source (parse.mjs, plan.mjs there).
// Old and new nodes are matched by an LCS on kind + title + body; in the gaps between matches, nodes of one
// kind whose texts mostly agree are paired as edits. Then: edits, new Cards, moves and Side reorders until
// every station has the new plan's parent, edge and order, and last the Cards the new plan no longer has are
// deleted (their Coordinates in the Literature tree detached first).
// Uses bounded apply_batch chunks (<=64 items, <=900 KiB authored text) when supported by zt, with a
// pre-flight slow-trap guard if an older zt binary would fall back to >50 serial planned RPCs.
// Writes <to>/state.json (new node id -> station) and <to>/sync.json (the match and the ops done).
// usage: node sync.mjs <key> --to <new work dir> [--work <old work dir>] [--dry] [--allow-slow-serial]
import fs from 'node:fs'
import crypto from 'node:crypto'
import { ARCHIVE_DB, args, connect, read, write, has, db, grams, cover, authoredFingerprint, authoredBytes, chunkBatchItems } from './lib.mjs'

const { key, work, flags } = args('usage: node sync.mjs <key> --to <dir> [--work <dir>] [--dry] [--allow-slow-serial]')
const argv = process.argv.slice(2)
const to = argv[argv.indexOf('--to') + 1]
if (!argv.includes('--to') || !to) { console.error('--to <new work dir> is required'); process.exit(2) }
const oldN = read(work, 'plan.json'), oldS = read(work, 'state.json')
const newN = read(to, 'plan.json')
const sub = read(work, 'subtree.json')
if (!has(to, 'subtree.json')) write(to, 'subtree.json', sub)

// ---------- match ----------
const sig = (n) => `${n.kind}\u0001${n.title}\u0001${n.body}`
const ids = new Map(); const h = (s) => { if (!ids.has(s)) ids.set(s, ids.size); return ids.get(s) }
const A = oldN.map((n) => h(sig(n))), B = newN.map((n) => h(sig(n)))
/** LCS by Hunt–Szymanski-like DP on rows of Int32 (n·m fits for books of a few thousand Cards). */
function lcs(a, b) {
  const n = a.length, m = b.length
  const dp = Array.from({ length: n + 1 }, () => new Uint16Array(m + 1))
  for (let i = n - 1; i >= 0; i--) for (let j = m - 1; j >= 0; j--) dp[i][j] = a[i] === b[j] ? dp[i + 1][j + 1] + 1 : Math.max(dp[i + 1][j], dp[i][j + 1])
  const pairs = []; let i = 0, j = 0
  while (i < n && j < m) { if (a[i] === b[j]) { pairs.push([i, j]); i++; j++ } else if (dp[i + 1][j] >= dp[i][j + 1]) i++; else j++ }
  return pairs
}
const same = lcs(A, B)
const map = new Map() // new index -> old index
const edits = []
const anchors = [[-1, -1], ...same, [oldN.length, newN.length]]
for (let k = 0; k + 1 < anchors.length; k++) {
  const [i0, j0] = anchors[k], [i1, j1] = anchors[k + 1]
  if (k > 0) map.set(j0, i0)
  // gap: old i0+1..i1-1, new j0+1..j1-1 — pair in order nodes of one kind whose texts agree
  let i = i0 + 1
  for (let j = j0 + 1; j < j1; j++) {
    for (let t = i; t < i1; t++) {
      const o = oldN[t], n = newN[j]
      if (o.kind !== n.kind) continue
      const go = grams(o.title + o.body), gn = grams(n.title + n.body)
      if (Math.min(cover(go, gn), cover(gn, go)) >= 0.6 || (o.kind === n.kind && o.title === n.title && n.kind !== 'p' && n.kind !== 'note')) {
        map.set(j, t); edits.push(j); i = t + 1; break
      }
    }
  }
}
const usedOld = new Set(map.values())
// a node that moved (a note re-hosted, a block taken out of a duplicate run) keeps its Card: same kind and body
const free = new Map()
oldN.forEach((o, i) => { if (!usedOld.has(i)) { const s = `${o.kind}\u0001${o.body}`; if (!free.has(s)) free.set(s, []); free.get(s).push(i) } })
newN.forEach((n, j) => {
  if (map.has(j)) return
  const l = free.get(`${n.kind}\u0001${n.body}`)
  if (!l?.length) return
  const i = l.shift(); map.set(j, i); usedOld.add(i)
  if (oldN[i].title !== n.title) edits.push(j)
})
const created = newN.map((_, j) => j).filter((j) => !map.has(j))
const deleted = oldN.map((_, i) => i).filter((i) => !usedOld.has(i))
const state = {}
for (const [j, i] of map) state[newN[j].id] = oldS[oldN[i].id]
const report = { same: same.length, edits: edits.length, created: created.length, deleted: deleted.length,
  editList: edits.map((j) => ({ new: newN[j].id, old: oldN[map.get(j)].id, from: newN[j].from, title: newN[j].title })),
  createdList: created.map((j) => ({ id: newN[j].id, kind: newN[j].kind, from: newN[j].from, title: newN[j].title })),
  deletedList: deleted.map((i) => ({ id: oldN[i].id, kind: oldN[i].kind, from: oldN[i].from, title: oldN[i].title, handle: oldS[oldN[i].id]?.handle })) }

const wantOf = (n) => ({ parent: n.parent === 'ROOT' ? sub.root_placement_id : state[n.parent]?.pid, edge: n.edge })

/** Estimate move, reorder and detach counts from live SQLite if available, else from old/new plans. */
function estimateStructuralOps(sqliteDb) {
  let estMoves = 0, estReorders = 0, estDetaches = 0
  if (sqliteDb && sub.tree_id) {
    const liveStmt = sqliteDb.prepare('select parent_coord_id parent, edge from coordinates where coord_id = ?')
    const sideKidsStmt = sqliteDb.prepare(`select coord_id from coordinates where parent_coord_id = ? and edge = 'side' order by slot`)
    const outsideStmt = sqliteDb.prepare(`select count(*) n from coordinates k where k.card_id = (select card_id from coordinates where coord_id = ?) and k.tree_id <> ?`)
    const kids = new Map()
    for (const n of newN) {
      const st = state[n.id]; if (!st) continue
      const w = wantOf(n), l = liveStmt.get(st.pid)
      if (!l || l.parent !== w.parent || l.edge !== w.edge) estMoves++
      if (n.edge === 'side' && w.parent) { if (!kids.has(w.parent)) kids.set(w.parent, []); kids.get(w.parent).push(st.pid) }
    }
    for (const [p, order] of kids) {
      const now = sideKidsStmt.all(p).map((r) => r.coord_id)
      if (now.join() !== order.join()) estReorders++
    }
    for (const i of deleted) {
      const st = oldS[oldN[i].id]; if (!st) continue
      estDetaches += outsideStmt.get(st.pid, sub.tree_id)?.n || 0
    }
  } else {
    const oldKids = new Map(), newKids = new Map()
    for (const o of oldN) {
      const st = oldS[o.id]; if (!st || o.edge !== 'side') continue
      const p = o.parent === 'ROOT' ? sub.root_placement_id : oldS[o.parent]?.pid
      if (p) { if (!oldKids.has(p)) oldKids.set(p, []); oldKids.get(p).push(st.pid) }
    }
    for (const [j, i] of map) {
      const n = newN[j], o = oldN[i]
      const oldP = o.parent === 'ROOT' ? sub.root_placement_id : oldS[o.parent]?.pid
      const newP = wantOf(n).parent
      if (oldP !== newP || o.edge !== n.edge) estMoves++
      if (n.edge === 'side' && newP && state[n.id]) { if (!newKids.has(newP)) newKids.set(newP, []); newKids.get(newP).push(state[n.id].pid) }
    }
    for (const [p, order] of newKids) if ((oldKids.get(p) || []).join() !== order.join()) estReorders++
  }
  const serialPlannedOps = estMoves + estReorders + estDetaches + deleted.length
  const estSerialSec = Math.round(edits.length * 0.08 + created.length * 0.25 + serialPlannedOps * 3.1)
  const estBatchedSec = Math.max(1, Math.round(
    Math.ceil(edits.length / 64) * 0.15 +
    Math.ceil(created.length / 64) * 0.35 +
    (Math.ceil(estMoves / 64) + Math.ceil(estReorders / 64) + Math.ceil(estDetaches / 64) + Math.ceil(deleted.length / 64)) * 0.6
  ))
  return { estMoves, estReorders, estDetaches, serialPlannedOps, estSerialSec, estBatchedSec }
}

let d = null
if (fs.existsSync(ARCHIVE_DB)) {
  try { d = await db() } catch { d = null }
}
const est = estimateStructuralOps(d)

if (flags.has('--dry')) {
  console.log(JSON.stringify({
    same: report.same, edits: report.edits, created: report.created, deleted: report.deleted,
    estimatedMoves: est.estMoves, estimatedReorders: est.estReorders, estimatedDetaches: est.estDetaches,
    estimatedWallSecondsBatched: est.estBatchedSec, estimatedWallSecondsSerial: est.estSerialSec,
  }))
  write(to, 'sync.json', report)
  d?.close?.()
  process.exit(0)
}

write(to, 'sync.json', report)
if (!d) d = await db()
const z = await connect()
const supported = await z.batchTools()
const canBatchEdits = supported.has('edit_card')
const requiredConnTools = ['create_connection_card', 'move_placement', 'reorder_coordinates', 'detach_coordinate', 'delete_card']
const canBatchConn = requiredConnTools.every((t) => supported.has(t))

// Pre-flight slow-trap guard: prevent accidentally launching a multi-hour serial sync when zt lacks Connection apply_batch.
const SLOW_TRAP_PLANNED_THRESHOLD = 50
if (!canBatchConn && est.serialPlannedOps > SLOW_TRAP_PLANNED_THRESHOLD) {
  const missing = requiredConnTools.filter((t) => !supported.has(t)).join(', ')
  const msg = `SLOW-TRAP GUARD: ${est.serialPlannedOps} unbatched planned coordinate op(s) (~${Math.max(1, Math.round(est.estSerialSec / 60))} min serial wall-clock vs ~${est.estBatchedSec}s batched) because connected zt lacks Connection apply_batch support (${missing}). Rebuild/install updated zt, or pass --allow-slow-serial to run serially anyway.`
  if (!flags.has('--allow-slow-serial')) {
    console.error(msg)
    z.close()
    d.close?.()
    process.exit(3)
  }
  console.error(`WARNING: ${msg}`)
}

const faults = []
const runTag = crypto.createHash('sha1').update(JSON.stringify(oldN) + '\0' + JSON.stringify(newN)).digest('hex').slice(0, 12)
const safeKey = key.replace(/[^A-Za-z0-9_.-]/g, '_') || 'book'
const safeId = (s) => String(s).replace(/[^A-Za-z0-9_.-]/g, '_') || 'item'
const opKey = (step, id, rev = 1) => `origsync-${runTag}/${safeKey}/${rev}/${step}/${safeId(id)}`
const hasAppliedOps = !!d.prepare("select 1 from sqlite_master where type='table' and name='applied_ops'").get()
const seenOp = hasAppliedOps ? d.prepare('select 1 from applied_ops where op_key = ?') : null
const freshOpKey = (step, id) => {
  let rev = 1
  while (seenOp?.get(opKey(step, id, rev))) rev++
  return opKey(step, id, rev)
}

/** Run a tool that answers with a plan first, then confirm it. */
async function planned(tool, a) {
  const p = await z.call(tool, a)
  if (p.error) return p
  const v = p.value
  if (v && v.applied === false && v.confirm) return z.call(tool, { ...a, confirm: v.confirm, plan_hash: v.plan_hash, expected_revision: v.expected_revision })
  return p
}

/** Run structural batch items (preview + confirm) in chunks <=64, falling back 1-by-1 if a chunk rejects. */
async function runStructuralBatched(items, singleFallback) {
  const out = []
  for (const chunk of chunkBatchItems(items, 64, 900 * 1024)) {
    const preview = await z.call('apply_batch', { items: chunk, preview: true, lean: true })
    if (!preview.error && preview.value?.complete && preview.value?.plan_hash) {
      const done = await z.call('apply_batch', { items: chunk, confirm: preview.value.plan_hash })
      if (!done.error && done.value?.applied && Array.isArray(done.value.results)) {
        out.push(...done.value.results)
        continue
      }
    }
    for (const item of chunk) {
      const r = await singleFallback(item)
      out.push(r)
    }
  }
  return out
}

const cardText = d.prepare('select c.text from coordinates k join card_identity i on i.card_id = k.card_id join cards c on c.row_id = i.card_row where k.coord_id = ?')

// ---------- 1. edits ----------
if (canBatchEdits && edits.length > 0) {
  const handles = [...new Set(edits.map((j) => state[newN[j].id]?.handle).filter(Boolean))]
  const liveCards = new Map()
  for (let i = 0; i < handles.length; i += 200) {
    const r = await z.call('get_cards', { addresses: handles.slice(i, i + 200), view: 'text' })
    if (!r.error && Array.isArray(r.value?.cards)) {
      for (const c of r.value.cards) liveCards.set(c.address, c)
    }
  }
  const editItems = []
  const singleEdits = []
  for (const j of edits) {
    const n = newN[j], st = state[n.id]
    const live = st ? liveCards.get(st.handle) : null
    if (live && live.title === n.title && live.body === n.body) continue
    const item = live ? {
      op_key: opKey('edit', n.id),
      client_ref: `e_${j}`,
      tool: 'edit_card',
      arguments: { at: st.handle, title: n.title, body: n.body, base_fingerprint: authoredFingerprint(live) },
    } : null
    if (item && authoredBytes(item.arguments) <= 900 * 1024) {
      editItems.push(item)
    } else {
      singleEdits.push(j)
    }
  }
  for (const chunk of chunkBatchItems(editItems, 64, 900 * 1024)) {
    const r = await z.call('apply_batch', { items: chunk })
    if (!r.error) continue
    for (const item of chunk) singleEdits.push(Number(item.client_ref.slice(2)))
  }
  for (const j of singleEdits) {
    const n = newN[j], st = state[n.id]
    const base = cardText.get(st.pid)?.text
    const r = await z.call('edit_card', { at: st.handle, title: n.title, body: n.body, ...(base ? { base } : {}) })
    if (r.error) faults.push(`edit ${n.id} ${st.handle}: ${JSON.stringify(r.error).slice(0, 300)}`)
  }
} else {
  for (const j of edits) {
    const n = newN[j], st = state[n.id]
    const base = cardText.get(st.pid)?.text
    const r = await z.call('edit_card', { at: st.handle, title: n.title, body: n.body, ...(base ? { base } : {}) })
    if (r.error) faults.push(`edit ${n.id} ${st.handle}: ${JSON.stringify(r.error).slice(0, 300)}`)
  }
}
write(to, 'state.json', state)

// ---------- 2. new Cards, in plan order (a parent is matched or created before its children) ----------
if (canBatchConn && created.length > 0) {
  let cur = [], curBytes = 0, inChunkRef = new Map()
  const flushCreates = async () => {
    if (!cur.length) return
    const items = cur.map((e) => e.item)
    const r = await z.call('apply_batch', { items })
    if (!r.error && Array.isArray(r.value?.results)) {
      for (let idx = 0; idx < cur.length; idx++) {
        const v = r.value.results[idx]?.result
        const n = cur[idx].n
        if (v) state[n.id] = { handle: v.address || v.handle, pid: v.placement_id || v.coord_id, coord: v.coord }
      }
    } else {
      for (const { n } of cur) {
        const parentPid = n.parent === 'ROOT' ? sub.root_placement_id : state[n.parent]?.pid
        if (!parentPid) { faults.push(`create ${n.id}: no parent ${n.parent}`); continue }
        const sr = await z.call('create_connection_card', { tree: sub.tree, parent_placement_id: parentPid, edge: n.edge, title: n.title, body: n.body, type: 'idea', op_key: opKey('create', `${n.id}-${n.from}`) })
        if (sr.error) { faults.push(`create ${n.id}: ${JSON.stringify(sr.error).slice(0, 300)}`); continue }
        const v = sr.value
        state[n.id] = { handle: v.address || v.handle, pid: v.placement_id || v.coord_id, coord: v.coord }
      }
    }
    cur = []; curBytes = 0; inChunkRef = new Map()
  }
  for (const j of created) {
    const n = newN[j]
    let parentPid = n.parent === 'ROOT' ? sub.root_placement_id : state[n.parent]?.pid
    let parentRef = !parentPid && inChunkRef.has(n.parent) ? `@@${inChunkRef.get(n.parent)}` : null
    if (!parentPid && !parentRef) { faults.push(`create ${n.id}: no parent ${n.parent}`); continue }
    const ref = `c_${j}`
    const argumentsObj = { tree: sub.tree, parent_placement_id: parentPid || parentRef, edge: n.edge, title: n.title, body: n.body, type: 'idea' }
    const b = authoredBytes(argumentsObj)
    if (cur.length > 0 && (cur.length >= 64 || curBytes + b > 900 * 1024)) {
      await flushCreates()
      if (!parentPid) {
        parentPid = state[n.parent]?.pid
        if (!parentPid) { faults.push(`create ${n.id}: no parent ${n.parent}`); continue }
        argumentsObj.parent_placement_id = parentPid
      }
    }
    if (b > 900 * 1024) {
      await flushCreates()
      const sr = await z.call('create_connection_card', { ...argumentsObj, op_key: opKey('create', `${n.id}-${n.from}`) })
      if (sr.error) { faults.push(`create ${n.id}: ${JSON.stringify(sr.error).slice(0, 300)}`); continue }
      const v = sr.value
      state[n.id] = { handle: v.address || v.handle, pid: v.placement_id || v.coord_id, coord: v.coord }
      continue
    }
    cur.push({ n, item: { op_key: opKey('create', `${n.id}-${n.from}`), client_ref: ref, tool: 'create_connection_card', arguments: argumentsObj } })
    curBytes += b
    inChunkRef.set(n.id, ref)
  }
  await flushCreates()
} else {
  for (const j of created) {
    const n = newN[j]
    const parentPid = n.parent === 'ROOT' ? sub.root_placement_id : state[n.parent]?.pid
    if (!parentPid) { faults.push(`create ${n.id}: no parent ${n.parent}`); continue }
    const r = await z.call('create_connection_card', { tree: sub.tree, parent_placement_id: parentPid, edge: n.edge, title: n.title, body: n.body, type: 'idea', op_key: `orig-${key}-sync-${n.id}-${n.from}` })
    if (r.error) { faults.push(`create ${n.id}: ${JSON.stringify(r.error).slice(0, 300)}`); continue }
    const v = r.value
    state[n.id] = { handle: v.address || v.handle, pid: v.placement_id || v.coord_id, coord: v.coord }
  }
}
write(to, 'state.json', state)

// ---------- 3. parents and edges, then Side order ----------
const live = d.prepare('select parent_coord_id parent, edge, slot from coordinates where coord_id = ?')
let moved = 0, reordered = 0
const want = wantOf
if (canBatchConn) {
  for (let pass = 0; pass < 32; pass++) {
    let changed = 0
    let chunk = []
    const movingInPass = new Set()
    const flushMoveChunk = async () => {
      if (!chunk.length) return
      const res = await runStructuralBatched(chunk.map((e) => e.item), async (item) => {
        const r = await planned('move_placement', item.arguments)
        if (r.error) { faults.push(`move ${item.arguments.placement_id}: ${JSON.stringify(r.error).slice(0, 300)}`); return null }
        return { result: r.value }
      })
      for (const r of res) {
        if (r && r.result && r.result.changed !== false) { moved++; changed++ }
        else if (r && !r.result) { /* fallback handled */ }
      }
      chunk = []
    }
    for (const n of newN) {
      const st = state[n.id]; if (!st) continue
      const w = want(n), l = live.get(st.pid)
      const parentDetachesMe = n.edge === 'direct' && movingInPass.has(n.parent)
      if (!l || (!parentDetachesMe && l.parent === w.parent && l.edge === w.edge)) continue
      movingInPass.add(n.id)
      const item = {
        op_key: freshOpKey('move', `${n.id}-p${pass}`),
        client_ref: `m_${pass}_${chunk.length}`,
        tool: 'move_placement',
        arguments: { placement_id: st.pid, destination: { parent_placement_id: w.parent, edge: w.edge } },
      }
      chunk.push({ n, item })
      if (chunk.length >= 64) await flushMoveChunk()
    }
    await flushMoveChunk()
    if (!changed) break
  }
} else {
  for (let pass = 0; pass < 32; pass++) {
    let changed = 0
    for (const n of newN) {
      const st = state[n.id]; if (!st) continue
      const w = want(n), l = live.get(st.pid)
      if (!l || (l.parent === w.parent && l.edge === w.edge)) continue
      const r = await planned('move_placement', { placement_id: st.pid, destination: { parent_placement_id: w.parent, edge: w.edge } })
      if (r.error) faults.push(`move ${n.id}: ${JSON.stringify(r.error).slice(0, 300)}`); else { moved++; changed++ }
    }
    if (!changed) break
  }
}

const kids = new Map()
for (const n of newN) if (n.edge === 'side' && state[n.id]) { const p = want(n).parent; if (!kids.has(p)) kids.set(p, []); kids.get(p).push(state[n.id].pid) }
const sideKids = d.prepare(`select coord_id from coordinates where parent_coord_id = ? and edge = 'side' order by slot`)
if (canBatchConn) {
  const reorderItems = []
  let rIdx = 0
  for (const [p, order] of kids) {
    const now = sideKids.all(p).map((r) => r.coord_id)
    if (now.join() === order.join()) continue
    const extra = now.filter((c) => !order.includes(c)) // Cards still to be deleted keep their place at the end
    reorderItems.push({
      op_key: freshOpKey('reorder', p),
      client_ref: `r_${rIdx++}`,
      tool: 'reorder_coordinates',
      arguments: { tree: sub.tree, parent_coord_id: p, order: [...order, ...extra] },
    })
  }
  if (reorderItems.length) {
    const res = await runStructuralBatched(reorderItems, async (item) => {
      const r = await planned('reorder_coordinates', item.arguments)
      if (r.error) { faults.push(`reorder ${item.arguments.parent_coord_id}: ${JSON.stringify(r.error).slice(0, 300)}`); return null }
      return { result: r.value }
    })
    for (const r of res) if (r && r.result && r.result.changed !== false) reordered++
  }
} else {
  for (const [p, order] of kids) {
    const now = sideKids.all(p).map((r) => r.coord_id)
    if (now.join() === order.join()) continue
    const extra = now.filter((c) => !order.includes(c)) // Cards still to be deleted keep their place at the end
    const r = await planned('reorder_coordinates', { tree: sub.tree, parent_coord_id: p, order: [...order, ...extra] })
    if (r.error) faults.push(`reorder ${p}: ${JSON.stringify(r.error).slice(0, 300)}`); else reordered++
  }
}

// ---------- 4. delete what the new plan no longer has, deepest first ----------
const outside = d.prepare(`select k.coord_id from coordinates k where k.card_id = (select card_id from coordinates where coord_id = ?) and k.tree_id <> ?`)
const cardOf = d.prepare('select card_id from coordinates where coord_id = ?')
let removed = 0
if (canBatchConn) {
  const detachItems = []
  const deleteItems = []
  let dIdx = 0, delIdx = 0
  for (const i of [...deleted].reverse()) {
    const st = oldS[oldN[i].id]; if (!st) continue
    for (const o of outside.all(st.pid, sub.tree_id)) {
      detachItems.push({
        op_key: opKey('detach', o.coord_id),
        client_ref: `x_${dIdx++}`,
        tool: 'detach_coordinate',
        arguments: { coord_id: o.coord_id, children: 'reattach' },
      })
    }
    const card = cardOf.get(st.pid)?.card_id
    if (!card) continue
    deleteItems.push({
      op_key: opKey('del', oldN[i].id),
      client_ref: `d_${delIdx++}`,
      tool: 'delete_card',
      arguments: { card_id: card, children: 'reattach' },
    })
  }
  if (detachItems.length) {
    await runStructuralBatched(detachItems, async (item) => {
      const r = await planned('detach_coordinate', item.arguments)
      if (r.error) { faults.push(`detach ${item.arguments.coord_id}: ${JSON.stringify(r.error).slice(0, 300)}`); return null }
      return { result: r.value }
    })
  }
  if (deleteItems.length) {
    const res = await runStructuralBatched(deleteItems, async (item) => {
      const r = await planned('delete_card', { ...item.arguments, op_key: `orig-${key}-sync-del-${item.client_ref}` })
      if (r.error) { faults.push(`delete ${item.arguments.card_id}: ${JSON.stringify(r.error).slice(0, 300)}`); return null }
      return { result: r.value }
    })
    for (const r of res) if (r && r.result) removed++
  }
} else {
  for (const i of [...deleted].reverse()) {
    const st = oldS[oldN[i].id]; if (!st) continue
    for (const o of outside.all(st.pid, sub.tree_id)) {
      const r = await planned('detach_coordinate', { coord_id: o.coord_id, children: 'reattach' })
      if (r.error) faults.push(`detach ${o.coord_id}: ${JSON.stringify(r.error).slice(0, 300)}`)
    }
    const card = cardOf.get(st.pid)?.card_id
    if (!card) continue
    const r = await planned('delete_card', { card_id: card, children: 'reattach', op_key: `orig-${key}-sync-del-${oldN[i].id}` })
    if (r.error) faults.push(`delete ${oldN[i].id} ${st.handle}: ${JSON.stringify(r.error).slice(0, 300)}`); else removed++
  }
}

// ---------- check ----------
let wrong = 0
for (const n of newN) {
  const st = state[n.id], l = st && live.get(st.pid), w = want(n)
  if (!l || l.parent !== w.parent || l.edge !== w.edge) wrong++
}
for (const [p, order] of kids) if (sideKids.all(p).map((r) => r.coord_id).join() !== order.join()) wrong++
z.close()
d?.close?.()
console.log(JSON.stringify({ edited: edits.length, created: created.length, moved, reordered, deleted: removed, wrongPlaces: wrong, faults }, null, 1))
