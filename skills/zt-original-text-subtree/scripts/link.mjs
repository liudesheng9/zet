// Step 6. Decide which original-text Cards each Literature Card was written from.
// usage: node link.mjs <key> [--work <dir>]   (writes links.json: {address: [node ids]} and links-report.json)
// Evidence, in order:
//  1. the digest's coverage.json: each Card's source lines (sections/sNN.md), found in the subtree by text;
//     a broad span (more than 2 targets) keeps only targets whose text overlaps the Card (bigram share);
//  2. divisions.json `main`: the Literature Card that leads a division gets the division's head Card;
//  3. a substantive Card still without a target: the section heading it summarizes, else the
//     paragraphs of its division that share most of their text with it.
// Term, Cited, Hub and index Cards and the root get no target: they are lists, not readings of the text.
import fs from 'node:fs'
import path from 'node:path'
import { args, read, write, has, db, DIGEST_ROOT, grams, cover, prose, plain } from './lib.mjs'

const { key, work } = args('usage: node link.mjs <key> [--work <dir>]')
const nodes = read(work, 'plan.json')
const pairs = read(work, 'pairs.json')
const spec = read(work, 'divisions.json')
const byId = Object.fromEntries(nodes.map((n) => [n.id, n]))
const run = path.join(DIGEST_ROOT, key)
const esc = key.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')

// ---------- the live Literature Cards ----------
const d = await db()
const live = d.prepare(`select c.location loc, c.card_title title, c.text text, c.card_type type from cards c
  where c.location like ? escape '\\'`).all(key.replace(/[%_\\]/g, '\\$&') + '/%')
const card = Object.fromEntries(live.map((c) => [c.loc, c]))
// An index Card (the digest's structure Card, a list of Links to other Cards) reads Cards, not the text.
const indexCard = (c) => { const ls = c.text.replace(/<!-- zt:reverse-links -->[\s\S]*/, '').split('\n').filter((l) => l.trim() && !l.startsWith('#')); const items = ls.filter((l) => /^- \[\[/.test(l)).length; return items >= 5 && items * 2 >= ls.length }
const substantive = (c) => !['term', 'cited', 'hub'].includes(c.type) && !indexCard(c)

// ---------- 1. coverage ----------
const links = {}
const source = {}
const norm = (s) => s.normalize('NFKC').replace(/\$\s*\^\s*\{[^}]*\}\s*\$/g, '').replace(/[\s$\\]/g, '')
const covFile = path.join(run, 'coverage.json')
if (fs.existsSync(covFile)) {
  // digest-time address -> live address, by unique title, else by the start of the body
  const auditFile = path.join(run, 'audit-cards.json')
  const oldmap = {}
  if (fs.existsSync(auditFile)) {
    const strip = (s) => (s || '').replace(/\[\[([^\]@|]*?)@[^\]]*\]\]/g, '$1').replace(/\[\[[^\]]*\]\]/g, '').replace(/<!-- zt:reverse-links -->[\s\S]*/, '').replace(/\s+/g, '')
    const byTitle = new Map(), byBody = new Map()
    for (const l of live) {
      (byTitle.get(l.title) || byTitle.set(l.title, []).get(l.title)).push(l)
      const b = strip(l.text.replace(/^# .*\n/, '')).slice(0, 200)
      ;(byBody.get(b) || byBody.set(b, []).get(b)).push(l)
    }
    for (const o of JSON.parse(fs.readFileSync(auditFile, 'utf8'))) {
      const t = byTitle.get(o.title)
      if (t && t.length === 1) { oldmap[o.address] = t[0].loc; continue }
      const b = byBody.get(strip(o.body).slice(0, 200))
      if (b && b.length === 1) oldmap[o.address] = b[0].loc
    }
  }
  const nodeOf = new Map()
  for (const n of nodes) for (const i of n.pairs) if (!nodeOf.has(i)) nodeOf.set(i, n.id)
  let big = ''
  const marks = []
  pairs.forEach((p, i) => { const t = norm(p.zhText || p.en || ''); if (!t) return; marks.push([big.length, i]); big += t + '\u0001' })
  const pairAt = (off) => { let lo = 0, hi = marks.length - 1; while (lo < hi) { const m = (lo + hi + 1) >> 1; if (marks[m][0] <= off) lo = m; else hi = m - 1 } return marks[lo][1] }
  const lineNode = {}
  const sections = path.join(run, 'sections')
  for (const f of fs.existsSync(sections) ? fs.readdirSync(sections).filter((f) => /^s\d+\.md$/.test(f)) : []) {
    lineNode[f] = {}
    fs.readFileSync(path.join(sections, f), 'utf8').split(/\r?\n/).forEach((line, k) => {
      const t = norm(line.replace(/^#+\s*/, ''))
      if (t.length < 4) return
      const off = big.indexOf(t.slice(0, Math.min(40, t.length)))
      if (off < 0) return
      const nid = nodeOf.get(pairAt(off))
      if (nid) lineNode[f][k + 1] = nid
    })
  }
  for (const c of JSON.parse(fs.readFileSync(covFile, 'utf8')).cards) {
    const at = fs.existsSync(auditFile) ? oldmap[c.address] : c.address
    if (!at || !card[at]) continue
    const ids = []
    for (const sp of c.spans) {
      const m = sp.match(/^(s\d+\.md):(\d+)(?:-(\d+))?$/)
      if (!m) continue
      for (let l = +m[2]; l <= +(m[3] || m[2]); l++) { const id = lineNode[m[1]]?.[l]; if (id && !ids.includes(id)) ids.push(id) }
    }
    if (ids.length) { links[at] = ids; source[at] = 'coverage' }
  }
}

// ---------- 2. division leads ----------
const leads = new Set()
for (const div of spec.divisions) {
  if (!div.main) continue
  const head = nodes.find((n) => n.division === div.key)
  if (head && card[div.main]) { links[div.main] = [head.id]; source[div.main] = 'lead'; leads.add(div.main) }
}

// ---------- refine broad spans ----------
const bodyGrams = {}
const cardGrams = (at) => (bodyGrams[at] ??= grams(prose(card[at].text)))
// a node cut from a shared source block (one note of a block of notes) is read from its own body: its Chinese lines
const pairUse = {}
for (const n of nodes) for (const i of n.pairs) pairUse[i] = (pairUse[i] || 0) + 1
const textOf = (n) => {
  if (n.pairs.some((i) => pairUse[i] > 1)) {
    const zh = (n.body || '').split('\n').filter((l) => /[\u3400-\u9fff]/.test(l)).join(' ')
    return zh || n.body || ''
  }
  return n.pairs.map((i) => pairs[i].zhText || pairs[i].en || '').join(' ')
}
const nodeGrams = {}
const ng = (n) => (nodeGrams[n.id] ??= grams(textOf(n)))
for (const [at, ids] of Object.entries(links)) {
  if (leads.has(at) || ids.length <= 2) continue
  const sc = ids.map((id) => ({ id, s: cover(ng(byId[id]), cardGrams(at)) }))
  const best = Math.max(...sc.map((x) => x.s))
  let keep = sc.filter((x) => x.s >= 0.3 || (x.s >= 0.15 && x.s >= 0.5 * best)).map((x) => x.id)
  if (!keep.length) keep = best >= 0.08 ? [sc.find((x) => x.s === best).id] : ids.slice(0, 3)
  links[at] = keep
}

// ---------- 3. substantive Cards still without a target ----------
const divOf = (at) => {
  const top = at.match(new RegExp(`^${esc}/(\\d+)`))
  const div = spec.divisions.find((x) => x.main === `${key}/${top?.[1]}`)
  if (!div) return nodes
  // a Part's chapters are divisions of their own, hung on the Part as Side successors: they belong to its pool
  const keys = new Set([div.key])
  for (let grew = true; grew;) {
    grew = false
    for (const [k, h] of Object.entries(divHead)) if (!keys.has(k) && h.edge === 'side' && keys.has(byId[h.parent]?.division)) { keys.add(k); grew = true }
  }
  // (endnotes printed at the back hang under the chapter's paragraphs: they belong to the chapter's pool)
  return nodes.filter((n) => (n.from >= div.from && n.to <= div.to) || keys.has(inDiv(n)))
}
const divHead = {}
for (const n of nodes) if (n.division && n.kind !== 'note' && !(n.division in divHead)) divHead[n.division] = n
// a division's head carries `division`, and a note the division it is printed in; every other node, and a note
// for this purpose, belongs to the division of the nearest head above it
const divMemo = {}
const inDiv = (n) => (divMemo[n.id] ??= (n.kind !== 'note' && n.division) || (n.parent ? inDiv(byId[n.parent]) : n.division || null))
const unlinked = []
// the source of divisions no Literature Card leads (contents, indexes and the front matter aside)
const orphans = nodes.filter((n) => spec.divisions.some((d) => !d.main && !['front', 'index', 'notes'].includes(d.kind) && n.from >= d.from && n.to <= d.to))
for (const c of live) {
  if (links[c.loc] || !substantive(c)) continue
  const pool = divOf(c.loc)
  const mine = grams(c.title) // a summary lead names its section in its title
  let best = null
  for (const n of pool) {
    if (!['section', 'chapter', 'part', 'division'].includes(n.kind)) continue
    const hg = grams(plain(n.title).replace(/[（(][^）)]*[）)]/g, '').replace(/^\s*(?:\d{1,3}|[IVX]{1,4}|[A-Z])[.、．]?\s+/, '')) // nor its section number (`3 阿拉伯…`)  // a heading's dates in brackets are not in the summary's title
    // a heading of two or three characters (`也门`, `实践`) is too short to score: the title must open on it and a colon
    if (hg.size < 3) { const ht = plain(n.title).replace(/^\s*(?:\d{1,3}|[IVX]{1,4}|[A-Z])[.、．]?\s+/, '').trim(); if (ht.length >= 2 && /^[：:]/.test(c.title.slice(ht.length)) && c.title.startsWith(ht)) best = { id: n.id, s: 1, size: 9 }; continue }
    // a heading with Chinese in it must meet the title in its Chinese, not only in Latin letter pairs (`B. al-Qayn部落`, `al-Qaryatayn`)
    const zh = new Set([...hg].filter((g) => /[\u3400-\u9fff]/.test(g)))
    if (zh.size && cover(zh, mine) < 0.5) continue
    const s = cover(hg, mine)
    if (!best || s > best.s || (s === best.s && hg.size > best.size)) best = { id: n.id, s, size: hg.size }
  }
  // a short heading needs more of itself in the title
  if (best && best.s >= (best.size <= 8 ? 0.7 : 0.6)) { links[c.loc] = [best.id]; source[c.loc] = 'heading'; continue }
  // a chapter lead that retells its chapter: its Side branch was read from one division, so it gets that division's head
  const below = {}
  let total = 0
  for (const [at, ids] of Object.entries(links)) if (at.startsWith(c.loc + '|')) for (const id of ids) { const k = inDiv(byId[id]); below[k] = (below[k] || 0) + 1; total++ }
  const [topDiv, cnt] = Object.entries(below).sort((a, b) => b[1] - a[1])[0] || []
  if (total >= 3 && cnt >= 0.8 * total && divHead[topDiv] && !Object.values(links).some((v) => v.length === 1 && v[0] === divHead[topDiv].id)) { links[c.loc] = [divHead[topDiv].id]; source[c.loc] = 'branch'; continue }
  const all = cardGrams(c.loc)
  // a Card read from a division no Literature Card leads (a bibliographic essay, appendices) but filed under a chapter:
  // the paragraph there that holds most of its text, when it clearly beats every paragraph of the Card's own division
  if (all.size >= 30) {
    const holds = (list) => list.filter((n) => ['p', 'list', 'table', 'note'].includes(n.kind) && ng(n).size >= 16).map((n) => ({ id: n.id, s: cover(all, ng(n)) })).sort((x, y) => y.s - x.s)
    const [o1, o2] = holds(orphans)
    const own = holds(pool)[0]
    if (o1 && o1.s >= 0.4 && o1.s >= 1.5 * (o2?.s || 0) && o1.s > (own?.s || 0)) { links[c.loc] = [o1.id]; source[c.loc] = 'orphan'; continue }
  }
  // one of several Cards read from one long paragraph or note: most of the Card's text stands in it, clearly more than in
  // any other. Tried before the text rule, which would also keep short notes whose words the Card shares
  if (all.size >= 30) {
    const rs = pool.filter((n) => ['p', 'list', 'table', 'note', 'figure'].includes(n.kind) && ng(n).size >= 16).map((n) => ({ id: n.id, s: cover(all, ng(n)) })).sort((a, b) => b.s - a.s)
    if (rs[0] && rs[0].s >= 0.45 && rs[0].s >= 1.3 * (rs[1]?.s || 0)) { links[c.loc] = [rs[0].id]; source[c.loc] = 'within'; continue }
  }
  // a block of a few characters (a signature, a place line, a masthead) is inside every long quotation: too short to match
  const sc = pool.filter((n) => ['p', 'list', 'table', 'note', 'figure'].includes(n.kind) && ng(n).size >= 16).map((n) => ({ id: n.id, s: cover(ng(n), all) })).filter((x) => x.s >= 0.35).sort((a, b) => b.s - a.s).slice(0, 3)
  if (sc.length) { links[c.loc] = sc.map((x) => x.id).sort((a, b) => nodes.indexOf(byId[a]) - nodes.indexOf(byId[b])); source[c.loc] = 'text'; continue }
  unlinked.push(`${c.loc} ${c.title}`)
}

// a Card that reads an index keeps its largest run of neighbouring index Cards: the coverage span of an index summary
// also catches entries of other letters that share its words (`England` under B, C and A)
const inIndex = (n) => spec.divisions.some((d) => d.kind === 'index' && n.from >= d.from && n.from <= d.to)
for (const [at, ids] of Object.entries(links)) {
  if (ids.length < 2 || !ids.every((id) => inIndex(byId[id]))) continue
  const pos = ids.map((id) => ({ id, i: nodes.indexOf(byId[id]) })).sort((x, y) => x.i - y.i)
  const runs = [[pos[0]]]
  for (const p of pos.slice(1)) { if (p.i - runs.at(-1).at(-1).i <= 3) runs.at(-1).push(p); else runs.push([p]) }
  const best = runs.reduce((x, r) => (r.length > x.length ? r : x))
  if (best.length >= 2) links[at] = best.map((p) => p.id)
}

write(work, 'links.json', links)
const sizes = Object.values(links).map((v) => v.length).sort((a, b) => a - b)
const by = {}
for (const s of Object.values(source)) by[s] = (by[s] || 0) + 1
const target = new Set(Object.values(links).flat())
const report = {
  cards: Object.keys(links).length, bySource: by, median: sizes[sizes.length >> 1], p90: sizes[Math.floor(sizes.length * 0.9)], max: sizes.at(-1),
  paragraphsWithAReader: nodes.filter((n) => n.kind === 'p' && target.has(n.id)).length, paragraphs: nodes.filter((n) => n.kind === 'p').length,
  substantiveCards: live.filter(substantive).length, unlinked,
  byText: Object.keys(source).filter((a) => source[a] !== 'coverage' && source[a] !== 'lead').map((a) => `${source[a]} ${a} ${card[a].title} -> ${links[a].map((id) => byId[id].title).join(' | ')}`),
}
write(work, 'links-report.json', report)
console.log(JSON.stringify({ ...report, byText: report.byText.length }, null, 1))
for (const l of report.byText) console.log(l)
