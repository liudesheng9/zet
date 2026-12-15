// Step 7. Give each Literature Card its original-text Cards as Side successors: Secondary Coordinates
// of the subtree Cards, appended after the Card's own Side successors (needs zt 0.78.0, MC3).
// One original-text Card may stand under several Literature Cards. Idempotent: a target already
// under the Card is skipped; --prune also detaches original-text Coordinates links.json no longer names
// (batched via apply_batch in chunks <=64 when supported by zt).
// usage: node sides.mjs <key> [--work <dir>] [--dry] [--prune] [--allow-slow-serial]
import crypto from 'node:crypto'
import { args, connect, read, write, has, db, chunkBatchItems } from './lib.mjs'

const { key, work, flags } = args('usage: node sides.mjs <key> [--work <dir>] [--dry] [--prune] [--allow-slow-serial]')
const links = read(work, 'links.json')
const state = read(work, 'state.json')
const sub = read(work, 'subtree.json')
const order = Object.fromEntries(read(work, 'plan.json').map((n, i) => [n.id, i]))
const d = await db()
const tree = (k) => d.prepare('select tree_id from trees where public_key = ?').get(k).tree_id
const LIT = tree(key), SUB = sub.tree_id || tree(sub.tree)
const filing = d.prepare(`select i.filing_coord_id coord, i.card_id from cards c join card_identity i on i.card_row = c.row_id where c.location = ?`)
const placed = d.prepare(`select c.coord_id, c.card_id from coordinates c
  join card_identity i on i.card_id = c.card_id join coordinates f on f.coord_id = i.filing_coord_id
  where c.tree_id = ? and c.parent_coord_id = ? and c.edge = 'side' and f.tree_id = ?`)
const cardOf = d.prepare('select i.card_id from card_identity i join coordinates f on f.coord_id = i.filing_coord_id where f.coord_id = ?')

const done = has(work, 'sides-done.json') ? read(work, 'sides-done.json') : {}
const faults = []
const addOps = []
const pruneOps = []
let cards = 0
for (const [at, ids] of Object.entries(links)) {
  const host = filing.get(at)
  if (!host) { faults.push(`${at}: no such Card`); continue }
  const want = [...ids].sort((a, b) => order[a] - order[b]).filter((id) => state[id])
  const wantCards = new Map(want.map((id) => [cardOf.get(state[id].pid)?.card_id, id]))
  const have = placed.all(LIT, host.coord, SUB)
  const haveCards = new Set(have.map((r) => r.card_id))
  const missing = want.filter((id) => !haveCards.has(cardOf.get(state[id].pid)?.card_id))
  const stale = have.filter((r) => !wantCards.has(r.card_id))
  if (!missing.length && !(flags.has('--prune') && stale.length)) continue
  cards++
  if (missing.length) addOps.push({ at, handles: missing.map((id) => state[id].handle) })
  if (flags.has('--prune')) {
    for (const s of stale) pruneOps.push({ at, coord_id: s.coord_id, reattach_to: host.coord })
  }
}

if (flags.has('--dry')) {
  const added = addOps.reduce((s, x) => s + x.handles.length, 0)
  const pruned = pruneOps.length
  const estBatchedSec = Math.max(1, Math.round(addOps.length * 0.08 + Math.ceil(pruned / 64) * 0.6))
  const estSerialSec = Math.round(addOps.length * 0.08 + pruned * 2.5)
  console.log(JSON.stringify({
    dry: true, cardsChanged: cards, added, pruned,
    estimatedWallSecondsBatched: estBatchedSec, estimatedWallSecondsSerial: estSerialSec,
    faults,
  }, null, 1))
  d.close?.()
  process.exit(0)
}

const z = await connect()
const supported = await z.batchTools()
const canBatchDetach = supported.has('detach_coordinate')
if (!canBatchDetach && pruneOps.length > 50 && !flags.has('--allow-slow-serial')) {
  console.error(`SLOW-TRAP GUARD: ${pruneOps.length} unbatched detach_coordinate prune op(s) (~${Math.max(1, Math.round(pruneOps.length * 2.5 / 60))} min serial) because connected zt lacks detach_coordinate in apply_batch. Rebuild/install updated zt, or pass --allow-slow-serial.`)
  z.close()
  d.close?.()
  process.exit(3)
}

let added = 0, pruned = 0, processed = 0
for (const { at, handles } of addOps) {
  const op = crypto.createHash('sha1').update(`${SUB}|${at}|${handles.join(',')}`).digest('hex').slice(0, 16)
  const r = await z.call('add_coordinates', { tree: key, parent: at, edge: 'side', targets: handles, op_key: `orig-side-${op}` })
  if (r.error || !r.value?.applied) { faults.push(`${at}: ${JSON.stringify(r.error ?? r.value).slice(0, 300)}`); break }
  added += r.value.added.length
  done[at] = [...(done[at] || []), ...r.value.added.map((x) => x.coord)]
  processed++
  if (processed % 50 === 0) { write(work, 'sides-done.json', done); console.log(new Date().toISOString(), processed, at) }
}

if (pruneOps.length) {
  const safeKey = key.replace(/[^A-Za-z0-9_.-]/g, '_') || 'book'
  const runTag = crypto.createHash('sha1').update(pruneOps.map((p) => p.coord_id).join(',')).digest('hex').slice(0, 12)
  const singleDetach = async (p) => {
    const plan = await z.call('detach_coordinate', { coord_id: p.coord_id, children: 'reattach', reattach_to: p.reattach_to })
    const v = plan.value
    const r = v && v.applied === false ? await z.call('detach_coordinate', { coord_id: p.coord_id, children: 'reattach', reattach_to: p.reattach_to, confirm: v.confirm, plan_hash: v.plan_hash, expected_revision: v.expected_revision }) : plan
    if (r.error) faults.push(`${p.at} prune ${p.coord_id}: ${JSON.stringify(r.error).slice(0, 300)}`); else pruned++
  }
  if (canBatchDetach) {
    const items = pruneOps.map((p, i) => ({
      op_key: `origprune-${runTag}/${safeKey}/1/detach/${p.coord_id}`,
      client_ref: `p_${i}`,
      tool: 'detach_coordinate',
      arguments: { coord_id: p.coord_id, children: 'reattach', reattach_to: p.reattach_to },
      _meta: p,
    }))
    for (const chunk of chunkBatchItems(items, 64, 900 * 1024)) {
      const payload = chunk.map(({ _meta, ...rest }) => rest)
      const preview = await z.call('apply_batch', { items: payload, preview: true, lean: true })
      if (!preview.error && preview.value?.complete && preview.value?.plan_hash) {
        const res = await z.call('apply_batch', { items: payload, confirm: preview.value.plan_hash })
        if (!res.error && res.value?.applied) { pruned += chunk.length; continue }
      }
      for (const entry of chunk) await singleDetach(entry._meta)
    }
  } else {
    for (const p of pruneOps) await singleDetach(p)
  }
}

write(work, 'sides-done.json', done)
z.close()
d.close?.()
console.log(JSON.stringify({ dry: false, cardsChanged: cards, added, pruned, faults }, null, 1))
