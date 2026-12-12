// Step 7. Give each Literature Card its original-text Cards as Side successors: Secondary Coordinates
// of the subtree Cards, appended after the Card's own Side successors (needs zt 0.78.0, MC3).
// One original-text Card may stand under several Literature Cards. Idempotent: a target already
// under the Card is skipped; --prune also detaches original-text Coordinates links.json no longer names.
// usage: node sides.mjs <key> [--work <dir>] [--dry] [--prune]
import crypto from 'node:crypto'
import { args, connect, read, write, has, db } from './lib.mjs'

const { key, work, flags } = args('usage: node sides.mjs <key> [--work <dir>] [--dry] [--prune]')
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

const z = flags.has('--dry') ? null : await connect()
const done = has(work, 'sides-done.json') ? read(work, 'sides-done.json') : {}
let added = 0, pruned = 0, cards = 0
const faults = []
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
  if (flags.has('--dry')) { added += missing.length; pruned += flags.has('--prune') ? stale.length : 0; continue }
  if (missing.length) {
    const handles = missing.map((id) => state[id].handle)
    const op = crypto.createHash('sha1').update(`${SUB}|${at}|${handles.join(',')}`).digest('hex').slice(0, 16)
    const r = await z.call('add_coordinates', { tree: key, parent: at, edge: 'side', targets: handles, op_key: `orig-side-${op}` })
    if (r.error || !r.value?.applied) { faults.push(`${at}: ${JSON.stringify(r.error ?? r.value).slice(0, 300)}`); break }
    added += r.value.added.length
    done[at] = [...(done[at] || []), ...r.value.added.map((x) => x.coord)]
  }
  if (flags.has('--prune')) {
    for (const s of stale) {
      const plan = await z.call('detach_coordinate', { coord_id: s.coord_id, children: 'reattach', reattach_to: host.coord })
      const v = plan.value
      const r = v && v.applied === false ? await z.call('detach_coordinate', { coord_id: s.coord_id, children: 'reattach', reattach_to: host.coord, confirm: v.confirm, plan_hash: v.plan_hash, expected_revision: v.expected_revision }) : plan
      if (r.error) faults.push(`${at} prune ${s.coord_id}: ${JSON.stringify(r.error).slice(0, 300)}`); else pruned++
    }
  }
  if (cards % 50 === 0) { write(work, 'sides-done.json', done); console.log(new Date().toISOString(), cards, at) }
}
write(work, 'sides-done.json', done)
z?.close()
console.log(JSON.stringify({ dry: flags.has('--dry'), cardsChanged: cards, added, pruned, faults }, null, 1))
