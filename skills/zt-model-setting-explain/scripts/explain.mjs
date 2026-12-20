// node explain.mjs survey <modelHead> [--out <file.md>]
// node explain.mjs check  <modelHead> [--json]
//
// The scripts of the zt-model-setting-explain skill. A formal model's setting part is the setting card
// (get_model's build.setting, normally <head>|a) with every card filed in its Side branches; the
// chapters are its Direct successors (<S>|1, <S>|2, ...). An explanation card explains exactly one
// display equation (or one displayed condition) of one setting-part card, and it is filed as a Side
// successor of that card, after the card's own Side branches.
//
// survey  lists every setting-part card with its display equations and the explanation card that
//         covers each, and writes the setting part's bodies to a Markdown file to read (default: the OS
//         temp folder; the path is printed).
// check   audits the explanation cards. Faults:
//   place     an explanation card that is not a Side successor of a setting-part Model part, or that is
//             filed under the notation card or under another explanation card
//   type      a card in the setting part that is neither a Model part nor an Idea Card
//   stray     an Idea Card in the setting part whose title does not open with 解读
//   title     the title is not `解读 <label>：<claim>`
//   one       the body holds no display equation, or more than one
//   match     the display equation is not one of the parent card's display equations (compared without
//             whitespace): copy it verbatim from the parent
//   order     an explanation card filed before one of the parent's own Side branches (a Model part):
//             explanation cards come after the settings, so no setting address moves
//   format    the body is not in the card format: a lead paragraph, **式子** first (the display and an
//             出处 line that links the parent), **逐项读法**, at least one of **怎样得出** / **为什么…** /
//             **经济含义**, **在模型中的作用** last, a 来源： line at the end
//   kind      a Link announced with a kind the explanation cannot have: rests-on to a card a reader meets
//             later (a chapter card, or a setting-part card filed after the explanation: it is built
//             from the equation, not a premise of it), or relaxes / objects to any card
//   duplicate two explanation cards of one parent explain the same equation
// Advice (`uncovered`): display equations of the setting part that no explanation card explains. Which
// equations to explain is a judgement (SKILL.md, "What to explain"); the advice is the list to judge.
// Exit 0 when there is no fault, 1 otherwise.

import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'

const SECTION = /^\*\*([^*\n]+)\*\*\s*$/
const TITLE = /^解读\s?\S[^：]*：\S/
const WHY = /^(怎样|为什么|经济含义)/

/** The display equations of a body (```chart fences dropped), in order, as {tex, label}. */
export function displays(body) {
  const text = String(body || '').replace(/```[\s\S]*?```/g, '')
  const out = []
  for (const m of text.matchAll(/\$\$([\s\S]+?)\$\$/g)) {
    const tex = m[1].trim()
    const tag = tex.match(/\\tag\s*\{\s*([^}]+?)\s*\}/)
    out.push({ tex, label: tag ? `(${tag[1].replace(/\s+/g, '')})` : null })
  }
  return out
}

export const norm = (tex) => String(tex).replace(/\s+/g, '')

/** The address segments below `base`, or null when `a` is not under it. */
const below = (a, base) => (a.startsWith(base + '|') ? a.slice(base.length + 1).split('|') : null)

/** True when `a` is in the setting part of setting card `S`: S itself or a card in its Side branches. */
export function inSettingPart(a, S) {
  if (a === S) return true
  const seg = below(a, S)
  return Boolean(seg && /^[a-z]+$/.test(seg[0]))
}

/** True when `a` is in a chapter of `S` (a Direct successor of S, or below one). */
export function inChapter(a, S) {
  const seg = below(a, S)
  return Boolean(seg && /^\d+$/.test(seg[0]))
}

/** The sections of a body: [{name, lines}], with the lead (text before the first heading) as name ''. */
export function sections(body) {
  // a term link in a heading reads as its label: **核心[[机制@key/9|a]]** is 核心机制
  const label = (t) => t.replace(/\[\[([^\[\]@|\n]+)@[^\[\]\n]+\]\]/g, '$1')
  const out = [{ name: '', lines: [] }]
  for (const line of String(body || '').split('\n')) {
    const h = line.match(SECTION)
    if (h) out.push({ name: label(h[1]).trim(), lines: [] })
    else out[out.length - 1].lines.push(line)
  }
  return out
}

/**
 * Format faults of one explanation card body; `parent` is the parent's address. `statement`: the parent states no
 * display equation, so the card opens with **陈述** (the statement in words) instead of **式子**.
 */
export function formatFaults(body, parent, { statement = false } = {}) {
  const first = statement ? '陈述' : '式子'
  const faults = []
  const secs = sections(body)
  const named = secs.slice(1)
  if (!secs[0].lines.join('').trim()) faults.push(`no lead paragraph before **${first}**`)
  if (!named.length || named[0].name !== first) faults.push(`the first section is not **${first}**`)
  else {
    const s = named[0].lines.join('\n')
    if (!statement && !/\$\$[\s\S]+?\$\$/.test(s)) faults.push('**式子** holds no display equation')
    if (!/出处：/.test(s) || !s.includes(`[[${parent}]]`)) faults.push(`**${first}** has no 出处： line that links the parent [[${parent}]]`)
  }
  if (!named.some((x) => x.name === '逐项读法')) faults.push('no **逐项读法** section')
  if (!named.some((x) => WHY.test(x.name))) faults.push('no **怎样得出**, **为什么…** or **经济含义** section')
  if (!named.length || named[named.length - 1].name !== '在模型中的作用') faults.push('the last section is not **在模型中的作用**')
  const lines = String(body || '').split('\n').map((l) => l.trim()).filter(Boolean)
  if (!lines.length || !lines[lines.length - 1].startsWith('来源：')) faults.push('the body does not end with a 来源： line')
  return faults
}

/**
 * The audit. `S` is the setting card; `parts` maps address -> {facet, title, body} for the model's
 * parts; `tree` is get_tree's card list in filing order ({address, parent, edge, type, title});
 * `texts` maps address -> {body, kinds} (get_cards text view) for the non-part cards of the setting part.
 */
export function audit({ S, parts, tree, texts }) {
  const isPart = (a) => Object.prototype.hasOwnProperty.call(parts, a)
  const isNotation = (a) => isPart(a) && /^符号/.test(parts[a].facet || '')
  const pos = new Map(tree.map((c, i) => [c.address, i]))
  const faults = []
  const fault = (kind, card, fix) => faults.push({ kind, card, fix })
  const inPart = tree.filter((c) => inSettingPart(c.address, S))
  const explanations = []

  for (const c of inPart) {
    if (isPart(c.address)) continue
    if (c.type !== 'idea') { fault('type', c.address, `${c.address} (${c.type}) is in the setting part but is neither a Model part nor an Idea Card: move it out of the setting part`); continue }
    if (!/^解读/.test(c.title || '')) { fault('stray', c.address, `${c.address} is an Idea Card in the setting part whose title does not open with 解读: make it an explanation card or move it out`); continue }
    explanations.push(c)
  }

  const covered = new Map() // parent -> Set(norm tex)
  for (const c of explanations) {
    const a = c.address
    const p = c.parent
    const body = texts[a]?.body ?? ''
    if (c.edge !== 'side' || !isPart(p) || !inSettingPart(p, S) || isNotation(p)) {
      fault('place', a, `${a} must be a Side successor of the setting-part card whose equation it explains (not of ${p || 'nothing'}${isNotation(p) ? ', the notation card' : ''}${p && !isPart(p) ? ', which is no Model part' : ''})`)
    }
    if (!TITLE.test(c.title || '')) fault('title', a, `${a}: the title must read 解读 <label>：<claim> (for example 解读 (2.17)：… or 解读假设 A.1：…)`)
    const own = displays(body)
    const statement = isPart(p) && displays(parts[p].body).length === 0
    if (statement ? own.length : own.length !== 1) fault('one', a, `${a} holds ${own.length} display equations: an explanation card shows exactly one (none when the parent states none); write other steps inline with $…$`)
    if (own.length >= 1 && isPart(p) && !statement) {
      const theirs = displays(parts[p].body).map((d) => norm(d.tex))
      if (!theirs.includes(norm(own[0].tex))) fault('match', a, `${a}: its display equation is not one of ${p}'s display equations: copy it verbatim from the parent`)
      else {
        const seen = covered.get(p) || new Set()
        if (seen.has(norm(own[0].tex))) fault('duplicate', a, `${a} explains an equation of ${p} that another explanation card already explains: merge the two`)
        seen.add(norm(own[0].tex))
        covered.set(p, seen)
      }
    }
    for (const f of formatFaults(body, p, { statement })) fault('format', a, `${a}: ${f}`)
    const kinds = texts[a]?.kinds || {}
    for (const [target, kind] of Object.entries(kinds)) {
      if (kind === 'rests-on' && (inChapter(target, S) || (pos.has(target) && pos.get(target) > pos.get(a)))) fault('kind', a, `${a} announces rests-on to ${target}, which a reader meets later: a downstream reference reads 见 [[…]] with no rests-on word (依赖, 依据, 用到, 代入, 基于, 沿用…) before it`)
      if (kind === 'relaxes' || kind === 'objects') fault('kind', a, `${a} announces ${kind} to ${target}: an explanation relaxes and objects to nothing; drop the word (扩展, 推广, 放宽, 反驳…) from that sentence`)
    }
    // An explanation card comes after every Model part filed as a Side successor of the same parent.
    if (isPart(p)) {
      const laterPart = tree.find((d) => d.parent === p && d.edge === 'side' && isPart(d.address) && pos.get(d.address) > pos.get(a))
      if (laterPart) fault('order', a, `${a} is filed before the setting ${laterPart.address}: explanation cards follow the parent's own Side branches`)
    }
    if (tree.some((d) => d.parent === a)) fault('place', a, `${a} has successors: an explanation card is a leaf; file each explanation under the setting card that states its equation`)
  }

  const uncovered = []
  for (const c of inPart) {
    if (!isPart(c.address) || isNotation(c.address)) continue
    const seen = covered.get(c.address) || new Set()
    for (const d of displays(parts[c.address].body)) if (!seen.has(norm(d.tex))) uncovered.push({ card: c.address, label: d.label, tex: d.tex })
  }
  return { faults, explanations: explanations.map((c) => c.address), uncovered }
}

/** The survey rows: every setting-part Model part with its display equations and their covering cards. */
export function survey({ S, parts, tree, texts }) {
  const isPart = (a) => Object.prototype.hasOwnProperty.call(parts, a)
  const rows = []
  for (const c of tree.filter((x) => inSettingPart(x.address, S) && isPart(x.address))) {
    const p = parts[c.address]
    const kids = tree.filter((d) => d.parent === c.address && !isPart(d.address) && /^解读/.test(d.title || ''))
    const by = new Map()
    for (const k of kids) for (const d of displays(texts[k.address]?.body)) by.set(norm(d.tex), k.address)
    rows.push({
      card: c.address,
      facet: p.facet || '',
      notation: /^符号/.test(p.facet || ''),
      equations: displays(p.body).map((d) => ({ label: d.label, tex: d.tex, covered_by: by.get(norm(d.tex)) || null })),
    })
  }
  return rows
}

async function load(head) {
  const { model, tree, cards } = await import('./zt.mjs')
  const m = model(head)
  if (!m || !m.build) throw new Error(`no model at ${head}`)
  const S = m.build.setting
  if (!S) throw new Error(`${head} has no setting card (build.setting is empty): run zt-model-settings first`)
  const parts = {}
  for (const p of m.parts || []) parts[p.address] = { facet: p.facet, title: p.title, body: p.body }
  const all = tree(head.split('/')[0])
  const inPart = all.filter((c) => inSettingPart(c.address, S))
  const extra = inPart.filter((c) => !parts[c.address]).map((c) => c.address)
  const texts = {}
  for (const c of cards(extra)) texts[c.address] = { body: c.body, kinds: c.kinds || {} }
  return { head, S, parts, tree: inPart, texts, level: m.level }
}

function main(argv) {
  const [cmd, head] = argv
  if (!['survey', 'check'].includes(cmd) || !head) {
    console.error('usage: node explain.mjs survey <modelHead> [--out <file.md>]\n       node explain.mjs check <modelHead> [--json]')
    process.exit(2)
  }
  return load(head).then((ctx) => {
    if (ctx.level && ctx.level !== 'formal') console.log(`note: ${head} is a ${ctx.level} model; this skill is written for formal (level 2) models`)
    if (cmd === 'survey') {
      const rows = survey(ctx)
      const i = argv.indexOf('--out')
      const out = i > 0 ? argv[i + 1] : path.join(fs.mkdtempSync(path.join(os.tmpdir(), 'zt-setting-explain-')), 'setting-part.md')
      const md = rows.map((r) => `\n\n=========== ${r.card} | ${r.facet}\n${ctx.parts[r.card].title}\n\n${ctx.parts[r.card].body}`).join('')
      fs.writeFileSync(out, md)
      console.log(`setting card ${ctx.S}; ${rows.length} setting-part cards; bodies written to ${out}`)
      for (const r of rows) {
        console.log(`${r.card}  ${r.facet}${r.notation ? '  (notation card: never explained)' : ''}`)
        for (const e of r.equations) console.log(`    ${e.label || '(no tag)'}  ${e.tex.replace(/\s+/g, ' ').slice(0, 70)}${e.covered_by ? `  -> ${e.covered_by}` : ''}`)
        if (!r.equations.length && !r.notation) console.log('    (no display equation)')
      }
      return 0
    }
    const r = audit(ctx)
    if (argv.includes('--json')) console.log(JSON.stringify(r, null, 2))
    else {
      for (const f of r.faults) console.log(`${f.kind}: ${f.fix}`)
      for (const u of r.uncovered) console.log(`advice uncovered: ${u.card} ${u.label || '(no tag)'} ${u.tex.replace(/\s+/g, ' ').slice(0, 60)}`)
      console.log(`explanations: ${r.explanations.length} cards; faults: ${r.faults.length}; uncovered equations: ${r.uncovered.length}`)
    }
    return r.faults.length ? 1 : 0
  })
}

if (import.meta.main) {
  main(process.argv.slice(2)).then((code) => process.exit(code), (e) => { console.error(e.message); process.exit(2) })
}
