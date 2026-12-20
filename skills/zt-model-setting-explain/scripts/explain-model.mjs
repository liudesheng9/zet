// node explain-model.mjs survey <key> --out <dir>
// node explain-model.mjs lint   <draftDir>
// node explain-model.mjs apply  <draftDir>
// node explain-model.mjs check  <key> [--skips <skips.json>]
// Each takes --heads <Model Card,Model Card,…>: only these models of the tree (a large book split over several writers).
//
// Claude's explanation cards for every model of one Literature tree (SKILL.md, "The whole model").
// Two kinds of card, both Idea Cards with no facet, both bound to the styles below:
//   直觉：<claim>            one per Model Card, a Side successor of it: the whole model in plain words
//   解读 <label>：<claim>    one per critical equation or result, a Side successor of the part that states it
//
// A draft directory holds one Markdown file per card, applied in file-name order:
//   parent: <address>
//   (blank line)
//   # <title>
//   <body>
// A body links a card of an earlier draft as [[@<file name without .md>]]; apply writes its address.
// skips.json in the directory maps an uncovered part's address to the reason it has no card.
// apply records {file: {address, hash}} in applied.json, so a second run edits only changed drafts.

import fs from 'node:fs'
import path from 'node:path'
import crypto from 'node:crypto'
import { displays, formatFaults, inSettingPart, norm, sections } from './explain.mjs'

export const SEAL = 'Claude 解读'
export const SURFACE = 'Claude 解读 · 纸面'
const PROVENANCE = /^来源：本卡是 Claude 的解读，原文见 \[\[/
const INTUITION = ['核心机制', /^(推理链条|识别思路)$/, '一个例子', '结论靠什么成立', '怎样读这个模型']

export const isExplanation = (title) => /^(直觉：|解读)/.test(title || '')
const strip = (body) => String(body || '').split('<!-- zt:reverse-links -->')[0].replace(/```chart[\s\S]*?```/g, '[chart]').trim()
const chapterOf = (facet) => /^第\s*\d+\s*章/.test(facet || '')

/** Faults of one card. `parent` = {address, isHead, body}; `title`, `body` as they are or will be stored. */
export function cardFaults({ title, body, parent }) {
  const faults = []
  const own = displays(body)
  if (parent.isHead) {
    if (!/^直觉：\S/.test(title)) faults.push('a card under the Model Card reads 直觉：<claim>')
    if (own.length) faults.push('a 直觉 card holds no display equation: write $…$')
    const secs = sections(body)
    if (!secs[0].lines.join('').trim()) faults.push('no lead paragraph')
    const names = secs.slice(1).map((s) => s.name)
    INTUITION.forEach((want, i) => {
      const at = names.findIndex((n) => (want instanceof RegExp ? want.test(n) : n === want))
      if (at !== i) faults.push(`section ${i + 1} must be ${want instanceof RegExp ? '推理链条 or 识别思路' : want} (found ${names[i] || 'nothing'})`)
    })
  } else {
    if (!/^解读\s?\S[^：]*：\S/.test(title)) faults.push('the title reads 解读 <label>：<claim>')
    const theirs = displays(parent.body).map((d) => norm(d.tex))
    if (theirs.length) {
      if (own.length !== 1) faults.push(`${own.length} display equations: show exactly one, every other step inline`)
      else if (!theirs.includes(norm(own[0].tex))) faults.push('its display equation is not copied verbatim from the parent')
    } else if (own.length) faults.push('the parent states no display equation: open with **陈述** and write $…$')
    faults.push(...formatFaults(body, parent.address, { statement: !theirs.length }))
  }
  const last = String(body).trim().split('\n').pop()
  if (!PROVENANCE.test(last)) faults.push('the last line must open with 来源：本卡是 Claude 的解读，原文见 [[<key>]]')
  return faults
}

/** The parts that must carry an explanation (or a reason in skips), and the advice list. */
export function coverage(model, children) {
  const has = (a) => (children.get(a) || []).length > 0
  const required = []
  const advice = []
  const parts = model.parts.filter((p) => p.address.startsWith(model.address + '|'))
  const need = (address, why) => { if (!has(address)) required.push({ address, why }) }
  if (!has(model.address)) required.push({ address: model.address, why: '直觉 card of the model' })
  const eq = (p) => displays(p.body).length > 0
  if (model.level === 'empirical') {
    const specs = parts.filter((p) => /^规格/.test(p.facet))
    const base = specs.find((p) => /基准|主/.test(p.facet)) || specs[0]
    if (base) need(base.address, '基准规格')
    for (const p of specs) if (p !== base && !has(p.address)) advice.push({ address: p.address, why: p.facet })
    const assumptions = parts.filter((p) => /^假设/.test(p.facet))
    if (assumptions.length && !assumptions.some((p) => has(p.address))) required.push({ address: assumptions[0].address, why: 'one identifying assumption of the model' })
    for (const c of parts.filter((p) => chapterOf(p.facet))) {
      const inside = [...children.keys()].some((a) => (a === c.address || a.startsWith(c.address + '|')) && has(a) && !/^规格/.test(parts.find((p) => p.address === a)?.facet || ''))
      if (!inside) required.push({ address: c.address, why: 'one estimate or result of the chapter' })
    }
  } else {
    for (const p of parts) {
      const must = model.level === 'concept' ? /^机制/.test(p.facet) || (/^设定/.test(p.facet) && eq(p))
        : /^(结果|基准|均衡定义|判据)/.test(p.facet) || (/^(设定|定义|假设)/.test(p.facet) && eq(p))
      if (must) need(p.address, p.facet)
      else if (!has(p.address) && /^(假设|设定)/.test(p.facet)) advice.push({ address: p.address, why: p.facet })
    }
  }
  return { required, advice }
}

/** The Model Card an address belongs to: the innermost head above it. */
export const headOf = (address, heads) => heads.filter((h) => address === h || address.startsWith(h + '|')).sort((a, b) => b.length - a.length)[0] ?? null

async function load(key, only) {
  const { reads, cards } = await import('./zt.mjs')
  const tree = reads([{ tool: 'get_tree', arguments: { tree: key } }])[0].cards
  const all = tree.filter((c) => c.type === 'model' && !c.facet).map((c) => c.address)
  for (const h of only || []) if (!all.includes(h)) throw new Error(`--heads: ${h} is no Model Card of ${key}`)
  const heads = only ? all.filter((h) => only.includes(h)) : all
  const text = new Map(cards(tree.filter((c) => heads.includes(headOf(c.address, all))).map((c) => c.address)).map((c) => [c.address, c]))
  const models = heads.map((h) => ({
    address: h, level: tree.find((c) => c.address === h).level, title: tree.find((c) => c.address === h).title,
    parts: tree.filter((c) => c.address.startsWith(h + '|') && c.facet && headOf(c.address, all) === h)
      .map((c) => ({ address: c.address, facet: c.facet, title: c.title, body: text.get(c.address)?.body || '' })),
  }))
  return { tree, heads, all, text, models }
}

const explanationsOf = (tree) => {
  const children = new Map()
  for (const c of tree) if (c.type === 'idea' && isExplanation(c.title) && c.parent) children.set(c.parent, [...(children.get(c.parent) || []), c])
  return children
}

/** The Links of a draft: [[address]], [[label@address]], or [[@<draft id>]] (target opens with @, no label). */
export const linksOf = (body) => [...body.matchAll(/\[\[([^\]]+)\]\]/g)].map(([, t]) => {
  const at = t.indexOf('@')
  return at > 0 ? { label: t.slice(0, at), target: t.slice(at + 1) } : { label: undefined, target: t }
})

export function readDrafts(dir) {
  return fs.readdirSync(dir).filter((f) => f.endsWith('.md')).sort().map((f) => {
    const m = fs.readFileSync(path.join(dir, f), 'utf8').replace(/\r\n/g, '\n').match(/^parent:\s*(\S+)\s*\n+# ([^\n]+)\n+([\s\S]+)$/)
    if (!m) return { id: f.slice(0, -3), error: 'the file must read: parent: <address>, a blank line, # <title>, the body' }
    return { id: f.slice(0, -3), parent: m[1], title: m[2].trim(), body: m[3].trim() }
  })
}

const readJson = (file) => (fs.existsSync(file) ? JSON.parse(fs.readFileSync(file, 'utf8')) : {})

async function lint(dir, only) {
  const drafts = readDrafts(dir)
  const { reads } = await import('./zt.mjs')
  const out = []
  const seen = new Set()
  const key = drafts.find((d) => d.parent)?.parent.split('/')[0]
  if (!key) throw new Error(`no draft in ${dir}`)
  const { tree, text, heads, all, models } = await load(key, only)
  const known = new Map(tree.map((c) => [c.address, c]))
  const foreign = new Set()
  const planned = new Map([...explanationsOf(tree)])
  for (const d of drafts) {
    const bad = (m) => out.push(`${d.id}: ${m}`)
    if (d.error) { bad(d.error); continue }
    const isHead = heads.includes(d.parent)
    if (!known.has(d.parent)) bad(`parent ${d.parent} does not exist`)
    else if (only && !heads.includes(headOf(d.parent, all))) bad(`parent ${d.parent} is outside --heads`)
    else if (!isHead && !known.get(d.parent).facet) bad(`parent ${d.parent} is no Model part`)
    else for (const f of cardFaults({ title: d.title, body: d.body, parent: { address: d.parent, isHead, body: strip(text.get(d.parent)?.body) } })) bad(f)
    for (const { label, target } of linksOf(d.body)) {
      if (target.startsWith('@')) { if (!seen.has(target.slice(1))) bad(`[[${target}]] names no earlier draft`) }
      else if (target.split('/')[0] === key) { if (!known.has(target)) bad(`[[${target}]] does not exist`) }
      else foreign.add(`${d.id}\t${target}`)
    }
    if (displays(d.body).some((x) => /\n\s*[-+*] /.test(x.tex))) bad('a line inside $$ opens with a list mark')
    seen.add(d.id)
    planned.set(d.parent, [...(planned.get(d.parent) || []), d])
  }
  if (foreign.size) {
    const rows = [...foreign].map((r) => r.split('\t'))
    const found = new Set(reads([{ tool: 'get_cards', arguments: { addresses: [...new Set(rows.map((r) => r[1]))].slice(0, 200), view: 'text' } }])[0].cards.map((c) => c.address))
    for (const [id, t] of rows) if (!found.has(t)) out.push(`${id}: [[${t}]] does not exist`)
  }
  const skips = readJson(path.join(dir, 'skips.json'))
  for (const m of models) {
    const c = coverage(m, planned)
    for (const r of c.required) if (!skips[r.address]) out.push(`uncovered: ${r.address} (${r.why})`)
    for (const r of c.advice) if (!skips[r.address]) console.log(`advice uncovered: ${r.address} (${r.why})`)
  }
  for (const l of out) console.log(l)
  console.log(`drafts: ${drafts.length}; faults: ${out.length}`)
  return out.length ? 1 : 0
}

async function styles() {
  const { reads } = await import('./zt.mjs')
  const list = reads([{ tool: 'list_card_styles', arguments: { workspace: 'agent' } }])[0].styles
  const id = (name) => list.find((s) => s.name === name)?.style_id ?? (() => { throw new Error(`no card style named ${name}`) })()
  return { seal: id(SEAL), surface: id(SURFACE) }
}

async function apply(dir, only) {
  if (await lint(dir, only)) { console.log('not applied: fix the faults first'); return 1 }
  const { call, reads } = await import('./zt.mjs')
  const { seal, surface } = await styles()
  const file = path.join(dir, 'applied.json')
  const applied = readJson(file)
  let made = 0; let edited = 0; let failed = 0
  for (const d of readDrafts(dir)) {
    const body = d.body.replace(/\[\[@([^\]]+)\]\]/g, (_, id) => `[[${applied[id]?.address ?? `@${id}`}]]`)
    if (/\[\[@/.test(body)) { console.log(`${d.id}: a card it links was not written`); failed++; continue }
    const hash = crypto.createHash('sha256').update(`${d.parent}\n${d.title}\n${body}`).digest('hex').slice(0, 16)
    const old = applied[d.id]
    if (old?.hash === hash) continue
    let out
    if (old) {
      const card = reads([{ tool: 'get_card', arguments: { at: old.address } }])[0]
      if (!isExplanation(card.title)) { console.log(`${d.id}: ${old.address} is no longer this card`); failed++; continue }
      out = call([{ tool: 'edit_card', arguments: { at: old.address, title: d.title, body, base: card.text } }])
    } else out = call([{ tool: 'create_successor', arguments: { at: d.parent, kind: 'side', type: 'idea', title: d.title, body } }])
    const ok = out.match(/^0 ok (\S+)/m)
    const notes = out.split('\n').filter((l) => /warning|advice|error/i.test(l)).map((l) => l.slice(0, 600))
    if (!ok) { console.log(`${d.id}: refused: ${out.slice(0, 900)}`); failed++; continue }
    for (const n of notes) console.log(`${d.id}: ${n}`)
    const address = old?.address ?? ok[1]
    applied[d.id] = { address, hash }
    fs.writeFileSync(file, JSON.stringify(applied, null, 1))
    if (old) edited++
    else {
      made++
      const s = call([{ tool: 'add_card_style', arguments: { at: address, style_id: seal } }, { tool: 'set_card_surface', arguments: { at: address, style_id: surface } }])
      if (/^\d+ error /m.test(s)) console.log(`${d.id}: style: ${s.slice(0, 400)}`)
    }
  }
  console.log(`created ${made}, edited ${edited}, failed ${failed}`)
  return failed ? 1 : 0
}

async function check(key, skipsFile, only) {
  const { tree, heads, all, text, models } = await load(key, only)
  const { seal, surface } = await styles()
  const skips = skipsFile ? readJson(skipsFile) : {}
  const children = explanationsOf(tree)
  const pos = new Map(tree.map((c, i) => [c.address, i]))
  const faults = []
  let n = 0
  for (const [p, list] of children) {
    const head = headOf(p, all)
    if (!head || !heads.includes(head)) continue
    const isHead = heads.includes(p)
    const S = head + '|a'
    // The tree lists chapters before the setting card's Side branches; a reader meets the setting part first.
    const later = (target, a) => pos.has(target) && (inSettingPart(target, S) === inSettingPart(a, S) ? pos.get(target) > pos.get(a) : inSettingPart(a, S) && target.startsWith(S + '|'))
    for (const c of list) {
      n++
      const t = text.get(c.address)
      for (const f of cardFaults({ title: c.title, body: strip(t.body), parent: { address: p, isHead, body: strip(text.get(p)?.body) } })) faults.push(`format ${c.address}: ${f}`)
      if (c.edge !== 'side' || tree.some((d) => d.parent === c.address)) faults.push(`place ${c.address}: a leaf Side successor is required`)
      for (const s of [seal, surface]) if (!c.style_ids?.includes(s)) faults.push(`style ${c.address}: not bound to ${s === seal ? SEAL : SURFACE}`)
      if (tree.some((d) => d.parent === p && d.edge === 'side' && d.facet && pos.get(d.address) > pos.get(c.address))) faults.push(`order ${c.address}: filed before a Model part of ${p}`)
      for (const [target, kind] of Object.entries(t.kinds || {})) {
        if (kind === 'rests-on' && later(target, c.address)) faults.push(`kind ${c.address}: rests-on to the later ${target}`)
        if (kind === 'relaxes' || kind === 'objects') faults.push(`kind ${c.address}: ${kind} to ${target}`)
      }
    }
    if (isHead && list.length > 1) faults.push(`duplicate ${p}: ${list.length} 直觉 cards`)
    const eqs = list.map((c) => displays(strip(text.get(c.address).body))[0]).filter(Boolean).map((d) => norm(d.tex))
    if (new Set(eqs).size !== eqs.length) faults.push(`duplicate ${p}: one equation explained twice`)
  }
  for (const m of models) for (const r of coverage(m, children).required) if (!skips[r.address]) faults.push(`uncovered ${r.address} (${r.why})`)
  for (const f of faults) console.log(f)
  console.log(`${key}: ${models.length} models, ${n} explanation cards, ${faults.length} faults`)
  return faults.length ? 1 : 0
}

async function survey(key, dir, only) {
  const { models, tree } = await load(key, only)
  const children = explanationsOf(tree)
  fs.mkdirSync(dir, { recursive: true })
  for (const m of models) {
    const c = coverage(m, children)
    const file = path.join(dir, `${m.address.replace(/[/|]/g, '_')}.md`)
    const { cards } = await import('./zt.mjs')
    const head = strip(cards([m.address])[0].body)
    fs.writeFileSync(file, `@@ ${m.address} [${m.level}]\n# ${m.title}\n\n${head}\n` + m.parts.map((p) => `\n@@ ${p.address} [${p.facet}]\n# ${p.title}\n\n${strip(p.body)}\n`).join(''))
    console.log(`${m.address} [${m.level}] ${m.title}\n  bodies: ${file} (${fs.statSync(file).size} bytes)`)
    for (const r of c.required) console.log(`  must: ${r.address}  ${r.why}`)
    for (const r of c.advice) console.log(`  may:  ${r.address}  ${r.why}`)
  }
  return 0
}

if (import.meta.main) {
  const [cmd, arg, ...rest] = process.argv.slice(2)
  const opt = (name) => (rest.includes(name) ? rest[rest.indexOf(name) + 1] : null)
  const only = opt('--heads')?.split(',').map((h) => h.trim()).filter(Boolean) || null
  const run = { survey: () => survey(arg, opt('--out') || path.join(process.cwd(), `explain-${arg}`), only), lint: () => lint(arg, only), apply: () => apply(arg, only), check: () => check(arg, opt('--skips'), only) }[cmd]
  if (!run || !arg) { console.error('usage: node explain-model.mjs survey <key> --out <dir> | lint <draftDir> | apply <draftDir> | check <key> [--skips <file>]; all take [--heads <head,head,…>]'); process.exit(2) }
  run().then((code) => process.exit(code), (e) => { console.error(e.message); process.exit(2) })
}
