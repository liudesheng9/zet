// Step 8 (after a source fix). Bring a written subtree in line with a new plan, in place: no rebuild,
// so the Cards that did not change keep their identity and their Side coordinates in the Literature tree.
// The new plan is made in a second work folder from the corrected source (parse.mjs, plan.mjs there).
// Old and new nodes are matched by an LCS on kind + title + body; in the gaps between matches, nodes of one
// kind whose texts mostly agree are paired as edits. Then: edits, new Cards, moves and Side reorders until
// every station has the new plan's parent, edge and order, and last the Cards the new plan no longer has are
// deleted (their Coordinates in the Literature tree detached first).
// Writes <to>/state.json (new node id -> station) and <to>/sync.json (the match and the ops done).
// usage: node sync.mjs <key> --to <new work dir> [--work <old work dir>] [--dry]
import { args, connect, read, write, has, db, grams, cover } from './lib.mjs'

const { key, work, flags } = args('usage: node sync.mjs <key> --to <dir> [--work <dir>] [--dry]')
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
console.log(JSON.stringify({ same: report.same, edits: report.edits, created: report.created, deleted: report.deleted }))
write(to, 'sync.json', report)
if (flags.has('--dry')) process.exit(0)

const d = await db()
const z = await connect()
const faults = []
/** Run a tool that answers with a plan first, then confirm it. */
async function planned(tool, a) {
  const p = await z.call(tool, a)
  if (p.error) return p
  const v = p.value
  if (v && v.applied === false && v.confirm) return z.call(tool, { ...a, confirm: v.confirm, plan_hash: v.plan_hash, expected_revision: v.expected_revision })
  return p
}
const cardText = d.prepare('select c.text from coordinates k join card_identity i on i.card_id = k.card_id join cards c on c.row_id = i.card_row where k.coord_id = ?')

// ---------- 1. edits ----------
for (const j of edits) {
  const n = newN[j], st = state[n.id]
  const base = cardText.get(st.pid)?.text
  const r = await z.call('edit_card', { at: st.handle, title: n.title, body: n.body, ...(base ? { base } : {}) })
  if (r.error) faults.push(`edit ${n.id} ${st.handle}: ${JSON.stringify(r.error).slice(0, 300)}`)
}
write(to, 'state.json', state)

// ---------- 2. new Cards, in plan order (a parent is matched or created before its children) ----------
const byId = Object.fromEntries(newN.map((n) => [n.id, n]))
for (const j of created) {
  const n = newN[j]
  const parentPid = n.parent === 'ROOT' ? sub.root_placement_id : state[n.parent]?.pid
  if (!parentPid) { faults.push(`create ${n.id}: no parent ${n.parent}`); continue }
  const r = await z.call('create_connection_card', { tree: sub.tree, parent_placement_id: parentPid, edge: n.edge, title: n.title, body: n.body, type: 'idea', op_key: `orig-${key}-sync-${n.id}-${n.from}` })
  if (r.error) { faults.push(`create ${n.id}: ${JSON.stringify(r.error).slice(0, 300)}`); continue }
  const v = r.value
  state[n.id] = { handle: v.address || v.handle, pid: v.placement_id || v.coord_id, coord: v.coord }
}
write(to, 'state.json', state)

// ---------- 3. parents and edges, then Side order ----------
const live = d.prepare('select parent_coord_id parent, edge, slot from coordinates where coord_id = ?')
const directChild = d.prepare(`select coord_id from coordinates where parent_coord_id = ? and edge = 'direct'`)
let moved = 0, reordered = 0
const want = (n) => ({ parent: n.parent === 'ROOT' ? sub.root_placement_id : state[n.parent]?.pid, edge: n.edge })
for (let pass = 0; pass < 3; pass++) {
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
const kids = new Map()
for (const n of newN) if (n.edge === 'side' && state[n.id]) { const p = want(n).parent; if (!kids.has(p)) kids.set(p, []); kids.get(p).push(state[n.id].pid) }
const sideKids = d.prepare(`select coord_id from coordinates where parent_coord_id = ? and edge = 'side' order by slot`)
for (const [p, order] of kids) {
  const now = sideKids.all(p).map((r) => r.coord_id)
  if (now.join() === order.join()) continue
  const extra = now.filter((c) => !order.includes(c)) // Cards still to be deleted keep their place at the end
  const r = await planned('reorder_coordinates', { tree: sub.tree, parent_coord_id: p, order: [...order, ...extra] })
  if (r.error) faults.push(`reorder ${p}: ${JSON.stringify(r.error).slice(0, 300)}`); else reordered++
}

// ---------- 4. delete what the new plan no longer has, deepest first ----------
const outside = d.prepare(`select k.coord_id from coordinates k where k.card_id = (select card_id from coordinates where coord_id = ?) and k.tree_id <> ?`)
const cardOf = d.prepare('select card_id from coordinates where coord_id = ?')
let removed = 0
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

// ---------- check ----------
let wrong = 0
for (const n of newN) {
  const st = state[n.id], l = st && live.get(st.pid), w = want(n)
  if (!l || l.parent !== w.parent || l.edge !== w.edge) wrong++
}
for (const [p, order] of kids) if (sideKids.all(p).map((r) => r.coord_id).join() !== order.join()) wrong++
z.close()
console.log(JSON.stringify({ edited: edits.length, created: created.length, moved, reordered, deleted: removed, wrongPlaces: wrong, faults }, null, 1))
