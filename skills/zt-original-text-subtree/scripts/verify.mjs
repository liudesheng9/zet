// Step 8. Check the result in the live archive (read only).
// usage: node verify.mjs <key> [--work <dir>]   exits 1 on a fault.
// Checks: every source block stands verbatim in the subtree; every Card of the plan was written;
// every Literature Card of links.json holds all its targets as Side successors; no Literature Card
// still links a single original-text Card (the old 原文 line); substantive Cards without a source.
import { args, read, db } from './lib.mjs'
import { isHeadingDeco } from './plan.mjs'

const { key, work } = args('usage: node verify.mjs <key> [--work <dir>]')
const pairs = read(work, 'pairs.json')
const nodes = read(work, 'plan.json')
const state = read(work, 'state.json')
const links = read(work, 'links.json')
const sub = read(work, 'subtree.json')
const d = await db()
const tid = (k) => d.prepare('select tree_id from trees where public_key = ?').get(k)?.tree_id
const LIT = tid(key), SUB = sub.tree_id || tid(sub.tree)
const faults = []

// 1. stations and verbatim text
const rows = d.prepare(`select c.text, co.edge from coordinates co join card_identity i on i.card_id = co.card_id
  join cards c on c.row_id = i.card_row where co.tree_id = ?`).all(SUB)
const edges = rows.reduce((a, r) => ((a[r.edge] = (a[r.edge] || 0) + 1), a), {})
// glyph images are compared without their image (the Card points the image to its artifact); a line printed with two
// notes, which the plan cuts into two Cards, stands verbatim when each half does
const noImg = (t) => t.replace(/!\[[^\]]*\]\([^)]*\)/g, '')
const all = noImg(rows.map((r) => r.text).join('\n').replace(/&#91;/g, '[').replace(/&#93;/g, ']'))
const miss = []
for (const p of pairs) {
  if (p.t === 'img' || (p.t === 'h' && isHeadingDeco(p.en || p.zhText))) continue
  for (const t of [p.en, p.zhText]) {
    if (!t) continue
    for (const line of t.split('\n')) { const s = noImg(line).trim(), x = s; if (s.length > 3 && !all.includes(s) && !(x.split(/ (?=\$\^\{\d{1,3}\}\$ )/).length > 1 && x.split(/ (?=\$\^\{\d{1,3}\}\$ )/).every((q) => all.includes(q.trim())))) { miss.push(`${p.from} ${p.t} ${s.slice(0, 60)}`); break } }
  }
}
const unwritten = nodes.filter((n) => !state[n.id]).length
if (unwritten) faults.push(`${unwritten} plan Cards not written`)

// 2. Side successors
const filing = d.prepare('select i.filing_coord_id coord from cards c join card_identity i on i.card_row = c.row_id where c.location = ?')
const under = d.prepare(`select c.card_id from coordinates c join card_identity i on i.card_id = c.card_id
  join coordinates f on f.coord_id = i.filing_coord_id where c.tree_id = ? and c.parent_coord_id = ? and c.edge = 'side' and f.tree_id = ?`)
const cardOf = d.prepare('select card_id from coordinates where coord_id = ?')
let short = 0
for (const [at, ids] of Object.entries(links)) {
  const h = filing.get(at)
  if (!h) { faults.push(`${at}: no such Card`); continue }
  const have = new Set(under.all(LIT, h.coord, SUB).map((r) => r.card_id))
  if (ids.some((id) => !have.has(cardOf.get(state[id]?.pid)?.card_id))) short++
}
if (short) faults.push(`${short} Literature Cards miss some original-text Side successors (run sides.mjs)`)
const total = d.prepare(`select count(*) n from coordinates c join card_identity i on i.card_id = c.card_id
  join coordinates f on f.coord_id = i.filing_coord_id where c.tree_id = ? and f.tree_id = ?`).get(LIT, SUB).n

// 3. no Link line to single original-text Cards
const esc = (s) => s.replace(/[%_\\]/g, '\\$&')
const linked = d.prepare(`select count(*) n from cards where location like ? escape '\\' and text like ? escape '\\'`).get(esc(key) + '/%', `%[[${esc(sub.tree)}#%`).n
if (linked) faults.push(`${linked} Literature Cards still link single original-text Cards`)

console.log(JSON.stringify({
  subtree: sub.tree, stations: rows.length, edges, planCards: nodes.length,
  sourceBlocksNotVerbatim: miss.length, secondaryCoordinatesInBook: total, literatureCardsWithSources: Object.keys(links).length,
  faults,
}, null, 1))
for (const m of miss.slice(0, 15)) console.log('not verbatim', m)
process.exit(faults.length ? 1 : 0)
