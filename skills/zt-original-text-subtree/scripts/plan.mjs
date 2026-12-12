// Step 4. Lay the pairs out as subtree Cards.
// usage: node plan.mjs <key> [--work <dir>]   (reads pairs.json, artifacts.json, divisions.json; writes plan.json)
// A node: {id, parent (node id or 'ROOT'), edge (direct|side), kind, title, body, pairs, from, to, num?, mark?}.
// The layout rules are the owner's (SKILL.md, "The layout"); change them there first.
import fs from 'node:fs'
import path from 'node:path'
import { args, read, write, has, clip, plain, ARCHIVE_DB } from './lib.mjs'

const firstSentence = (s) => { const t = plain(s).trim(); const m = t.match(/^.{6,}?[。！？；]/); return m ? m[0] : t }
const both = (p) => [p.en, p.zhText].filter(Boolean).join('\n\n')
export const isHeadingDeco = (t) => /^(\$?\\?(because|sim|approx)|\\~|~|∵|\d{1,2}$|[IVX]+$)/.test(t.replace(/^#+\s*/, '').trim()) && plain(t).replace(/[\s\\~:∵$]|because|sim|approx/g, '').length <= 4
/** A chapter number heading ("Chapter I", "第 2 章", "第三章"). It opens a chapter's title block; the title follows it. */
export const isChapterNumber = (t) => /^(chapter\s+([0-9]{1,2}|[ivxl]{1,6}|(one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|thirteen|fourteen|fifteen|sixteen|seventeen|eighteen|nineteen|twenty)(-(one|two|three|four|five|six|seven|eight|nine))?)|第\s*[0-9一二三四五六七八九十]{1,3}\s*章)$/i.test(plain(t.replace(/^#+\s*/, '')).trim())
const endsSentence = (s) => /[.!?:;'"’”)\]]\s*$/.test(plain(s).trim()) || /\$\s*$/.test(s.trim())
const startsLower = (s) => /^[a-z(]/.test(plain(s).trim())
/** `[[` in copied text would be read as a Link: store it as entities, which render the same. */
export const escapeLinks = (body) => body.replace(/\\\[\\\[/g, '\\[&#91;').replace(/\\\]\\\]/g, '\\]&#93;').replace(/\[\[/g, '[&#91;').replace(/\]\]/g, ']&#93;')

/** spec = divisions.json: {title: {en, zh}, titlePageEnd, divisions: [{key, kind, from, to, n?, label?, en?, zh?, title?}]} */
/** ORN: file names of ornament images (a few hundred bytes: flourishes at a heading), left out. */
export function buildPlan(pairs, spec, ART, ORN = new Set()) {
  pairs.forEach((p, i) => (p.i = i))
  const art = (p) => ART[p.split('/').pop()]
  const nodes = []
  let seq = 0
  const add = (n) => { n.id = 'n' + (++seq); nodes.push(n); return n }
  let prevTop = null // previous top-line node
  let partNode = null
  const chains = {}   // division key -> its chain nodes, for endnotes (kind notes)
  // A block belongs to the narrowest division that holds it: an inset (plates bound inside a chapter)
  // takes its lines out of the division around it.
  const owner = pairs.map((p) => spec.divisions.filter((x) => p.from >= x.from && p.from <= x.to).sort((a, b) => (a.to - a.from) - (b.to - b.from))[0]?.key)

  for (const raw of spec.divisions) {
    const d = { ...raw, part: raw.kind === 'part', index: raw.kind === 'index', plates: raw.kind === 'plates', n: raw.kind === 'chapter' ? raw.n : undefined }
    const ps = pairs.filter((p) => owner[p.i] === d.key)
    // ---------- the division Card ----------
    let head
    if (d.part) {
      head = add({ kind: 'part', parent: prevTop ? prevTop.id : 'ROOT', edge: 'direct', title: `${d.label} ${d.zh}`.trim(), body: [d.en, d.zh].filter(Boolean).join('\n\n'), pairs: ps.map((p) => p.i), from: d.from, to: d.to, division: d.key })
      prevTop = head; partNode = head
      continue
    }
    let label = d.label
    let body, title
    let rest = ps
    if (d.n != null) {
      // chapter: number decoration, English title heading(s), Chinese title heading(s), author line(s)
      const hs = []
      while (rest.length && (rest[0].t === 'h' || rest[0].t === 'img') && hs.filter((h) => h.t === 'h').length < 6) {
        const h = rest[0]
        if (h.t === 'img') { rest = rest.slice(1); continue }
        // stop at a section heading: the title headings come first, the Chinese title closes them
        if (hs.some((x) => x.zhText && !isChapterNumber(x.en || x.zhText)) && !isHeadingDeco(h.en || h.zhText)) break
        hs.push(h); rest = rest.slice(1)
      }
      const titleHs = hs.filter((h) => !isHeadingDeco(h.en || h.zhText) && !isChapterNumber(h.en || h.zhText))
      const authors = []
      while (rest.length && rest[0].t === 'p' && !rest[0].zhText && rest[0].en.length < 60) { authors.push(rest[0]); rest = rest.slice(1) }
      const enT = titleHs.map((h) => h.en).filter(Boolean).join(' ')
      const zhT = titleHs.map((h) => h.zhText).filter(Boolean).join(' ')
      // the number is in the title already: 第 1 章　景观 -> 景观, Chapter 1. The Landscape -> The Landscape
      title = `第 ${d.n} 章 ${zhT.replace(/^第\s*[0-9一二三四五六七八九十]{1,3}\s*章[\s　:：.]+/, '') || enT.replace(/^chapter\s+\S+?[.:]?\s+/i, '')}`
      // the book's own number heading (`Chapter I`, `第一章`) when it has one, else the bare number
      const numHs = hs.filter((h) => isChapterNumber(h.en || h.zhText)).flatMap((h) => [h.en, h.zhText]).filter(Boolean).map((t) => `**${t}**`)
      body = [...(numHs.length ? numHs : [`**${d.n}**`]), enT && `**${enT}**`, zhT && `**${zhT}**`, authors.map((a) => a.en).join('\n\n')].filter(Boolean).join('\n\n')
      label = String(d.n)
      const parent = partNode ? { parent: partNode.id, edge: 'side' } : { parent: prevTop ? prevTop.id : 'ROOT', edge: 'direct' }
      head = add({ kind: 'chapter', ...parent, title, body, pairs: [...hs, ...authors].map((p) => p.i), from: d.from, to: d.to, chapter: d.n, division: d.key })
      if (!partNode) prevTop = head
    } else if (d.kind === 'front') {
      title = d.title
      body = `**Front matter**\n\n**卷首**\n\n${spec.title.en} · ${spec.title.zh}`
      head = add({ kind: 'division', parent: prevTop ? prevTop.id : 'ROOT', edge: 'direct', title, body, pairs: [], from: d.from, to: d.to, division: d.key })
      prevTop = head
      label = d.label || '前'
    } else {
      // index, plates or other back matter: a top-line division opened by its own headings
      const hs = []
      // the division's own heading, up to its translation; later headings open its sections (in a notes division they name the chapters)
      while (rest.length && rest[0].t === 'h' && !(hs.length && (d.kind === 'notes' || hs.some((x) => x.zhText)))) { hs.push(rest[0]); rest = rest.slice(1) }
      const enT = hs.map((h) => h.en).filter(Boolean).join(' ')
      const zhT = hs.map((h) => h.zhText).filter(Boolean).join(' ')
      title = d.plates ? `图版 ${zhT}`.replace('图版 图版', '图版') : (zhT.startsWith(d.label) ? zhT : `${d.label} ${zhT}`.trim())
      body = [enT && `**${enT}**`, zhT && `**${zhT}**`].filter(Boolean).join('\n\n') || `**${d.label}**`
      head = add({ kind: 'division', parent: prevTop ? prevTop.id : 'ROOT', edge: 'direct', title, body, pairs: hs.map((p) => p.i), from: d.from, to: d.to, division: d.key })
      prevTop = head
      label = d.plates ? '图版' : d.label
    }

    // ---------- the body of the division ----------
    let section = null   // current section head node
    let chainTail = null // last chain node of the current section (or of the opening chain)
    let pn = 0           // paragraph number in the division
    const chain = []     // chain nodes of the whole division, for note and figure attachment
    let pendingImgs = []
    let lastTable = null
    let pageStart = 0    // chain index where the current page begins (after the last note run)
    let afterNotes = false
    const usedMarks = new Set()
    let noteTarget = null // in a notes division: the division whose paragraphs carry the current section's marks

    const chainAdd = (n) => {
      if (chainTail) { n.parent = chainTail.id; n.edge = 'direct' }
      else if (section) { n.parent = section.id; n.edge = 'direct' }
      else { n.parent = head.id; n.edge = 'side' }
      add(n); chainTail = n; chain.push(n)
      if (afterNotes) { pageStart = chain.length - 1; afterNotes = false }
      return n
    }
    const sideOf = (host, n) => { n.parent = host.id; n.edge = 'side'; return add(n) }
    // images no caption claimed before the next heading: a figure beside the paragraph each came after
    const flushImages = () => {
      if (!pendingImgs.length || d.n == null) return
      for (const im of pendingImgs) {
        const sha = art(im.path)
        if (!sha) continue
        const host = im.host || chainTail || chain.at(-1) || section || head
        sideOf(host, { kind: 'figure', title: `${host.num ? host.num + ' ' : ''}插图`, body: `![插图](artifact:${sha})`, pairs: [im.i], from: im.from, to: im.to })
      }
      pendingImgs = []
    }

    // notes are numbered per page in many books: look for the mark on the current page first
    const markRe = (mark) => new RegExp(`(\\^\\s*\\{\\s*${mark.replace(/[*]/g, '\\*')}\\s*\\})|${{ 1: '¹', 2: '²', 3: '³', 4: '⁴', 5: '⁵', 6: '⁶', 7: '⁷', 8: '⁸', 9: '⁹' }[mark] || 'NOPE'}`)
    const findHostForMark = (mark) => {
      const re = markRe(mark)
      for (let k = chain.length - 1; k >= Math.max(0, pageStart); k--) if (re.test(chain[k].body)) return chain[k]
      // a mark met before in this division means page-local numbering: never look onto an earlier page
      if (!usedMarks.has(mark)) for (let k = Math.max(0, pageStart) - 1, seen = 0; k >= 0 && seen < 6; k--, seen++) if (re.test(chain[k].body)) return chain[k]
      return null
    }
    const figRefs = (cap) => { const m = plain(cap).match(/(?:Figure|Fig\.|Plate)\s+([0-9IVXLivxl]+(?:\.[0-9]+)?)/); return m ? m[1] : null }
    const findHostForFig = (ref) => {
      if (!ref) return null
      const esc = ref.replace('.', '\\.')
      const re = new RegExp(`(Figs?\\.|Figures?|图)\\s*(?:[0-9.]+\\s*(?:,|and|与|、|–|-)\\s*)*${esc}(?![0-9])`)
      for (let k = chain.length - 1, seen = 0; k >= 0 && seen < 20; k--, seen++) if (re.test(chain[k].body)) return chain[k]
      return null
    }

    // short-line runs (title pages, contents, inscriptions, index entries) become one Card
    const isShort = (p) => p.t === 'p' && (p.en || '').length < 90 && (p.zhText || '').length < 60 && !/[.。]$/.test((p.en || '').trim().replace(/\d+$/, ''))
    if (d.kind === 'front' && spec.titlePageEnd > 0) {
      const tp = rest.filter((p) => p.from <= spec.titlePageEnd)
      rest = rest.filter((p) => p.from > spec.titlePageEnd)
      if (tp.length) {
        const imgs = tp.filter((p) => p.t === 'img').map((p) => `![卷首插图](artifact:${art(p.path)})`)
        const lines = tp.filter((p) => p.t !== 'img').map((p) => [p.en, p.zhText].filter(Boolean).join('  \n'))
        chainAdd({ kind: 'list', num: `${label}·0`, title: `${label}·0 书名页：${spec.title.en}`, body: [...imgs, ...lines].join('\n\n'), pairs: tp.map((p) => p.i), from: tp[0].from, to: Math.max(...tp.map((p) => p.to)) })
      }
    }
    for (let k = 0; k < rest.length; k++) {
      let p = rest[k]
      if (p.t === 'h') {
        if (isHeadingDeco(p.en || p.zhText)) continue
        flushImages()
        const t = p.zhText || p.en
        if (d.kind === 'notes') noteTarget = d.sections?.[plain(p.en || p.zhText).trim()] ?? null
        section = add({ kind: 'section', parent: head.id, edge: 'side', title: clip(plain(t), 60), body: [p.en && `**${p.en}**`, p.zhText && `**${p.zhText}**`].filter(Boolean).join('\n\n'), pairs: [p.i], from: p.from, to: p.to })
        chainTail = null; lastTable = null
        continue
      }
      if (p.t === 'img') { if (!ORN.has(p.path.split('/').pop())) pendingImgs.push({ ...p, host: chainTail || chain.at(-1) }); continue }
      // a caption: a cap block, or a numbered line right after an image (`2. Google Earth image of Lahun area.`)
      const isCap = p.t === 'cap' || (pendingImgs.length && rest[k - 1]?.t === 'img' && p.t === 'p' && /^\d{1,3}[a-z]?\.\s/.test(plain(p.en || p.zhText || '').trim()))
      if (isCap || (pendingImgs.length && p.t === 'p' && /^\([a-z]\)$/.test((p.en || '').trim()))) {
        if (!isCap) { pendingImgs.at(-1).label = p.en.trim(); pendingImgs.at(-1).labelPair = p.i; continue }
        const imgs = pendingImgs; pendingImgs = []
        const sha = imgs.map((im) => art(im.path)).filter(Boolean)
        const capEn = p.en, capZh = p.zhText
        const fbody = [...imgs.map((im) => art(im.path) ? `![${clip(plain(capZh || capEn), 40).replace(/[\[\]]/g, '')}${im.label ? ' ' + im.label : ''}](artifact:${art(im.path)})` : null).filter(Boolean), capEn, capZh].filter(Boolean).join('\n\n')
        const n = { kind: 'figure', title: clip(plain(capZh || capEn).replace(/^\([a-z]\)\s*/, ''), 48), body: fbody, pairs: [...imgs, p].flatMap((x) => (x.labelPair != null ? [x.i, x.labelPair] : [x.i])), from: (imgs[0] || p).from, to: p.to, missingImg: imgs.length - sha.length }
        if (d.plates) chainAdd(n)
        else {
          const host = findHostForFig(figRefs(capEn || capZh)) || chainTail || chain.at(-1)
          if (host) sideOf(host, n); else chainAdd(n)
        }
        continue
      }
      // spec.numberedNotes: the book prints its footnotes as numbered lines (`1. ODB, s.v. "Apion."`). Such a
      // line is a note when a paragraph of its page carries the mark; otherwise it stays a paragraph.
      if (spec.numberedNotes && p.t === 'p' && !d.index) {
        const m = plain(p.en || p.zhText || '').trim().match(/^(\d{1,3})\.\s/)
        if (m && findHostForMark(m[1])) { p = { ...p, t: 'note', mark: m[1] }; rest[k] = p }
      }
      if (p.t !== 'note' && rest[k - 1] && rest[k - 1].t === 'note') afterNotes = true
      if (p.t === 'note') {
        // an endnote hangs on the paragraph of its chapter that carries its mark
        const endHost = noteTarget ? (chains[noteTarget] || []).find((n) => markRe(p.mark).test(n.body)) : null
        const host = endHost || (lastTable && /^[a-z]$/.test(p.mark) ? lastTable : null) || findHostForMark(p.mark) || lastTable || chainTail || chain.at(-1) || section || head
        usedMarks.add(p.mark)
        sideOf(host, { kind: 'note', title: `${host.num ? host.num + ' ' : ''}注 ${p.mark} ${clip(plain(p.zhText || p.en), 30)}`, body: both(p), pairs: [p.i], from: p.from, to: p.to, mark: p.mark })
        continue
      }
      if (p.t === 'table' || p.t === 'tcap') {
        if (p.t === 'tcap' && rest[k + 1] && rest[k + 1].t === 'table') {
          // a caption before the table joins it
          const t = rest[k + 1]; k++
          lastTable = chainAdd({ kind: 'table', num: `${label}·${++pn}`, title: `${label}·${pn} ${clip(plain(p.zhText || p.en), 40)}`, body: [p.en, p.zhText, t.en].filter(Boolean).join('\n\n'), pairs: [p.i, t.i], from: p.from, to: t.to })
          continue
        }
        if (p.t === 'table') {
          const prev = chainTail && chainTail.kind === 'p' && chainTail.pairs.length === 1 && [...(pairs[chainTail.pairs[0]].en || '')].length < 120 ? chainTail : null
          lastTable = chainAdd({ kind: 'table', num: `${label}·${++pn}`, title: `${label}·${pn} 表格${prev ? '：' + clip(plain(pairs[prev.pairs[0]].zhText || pairs[prev.pairs[0]].en), 30) : ''}`, body: p.en, pairs: [p.i], from: p.from, to: p.to })
          continue
        }
        // a table caption with no table after it: an ordinary paragraph
      }
      // ---------- paragraphs ----------
      if (isShort(p) && (d.index || d.n == null || (rest[k + 1] && isShort(rest[k + 1])))) {
        const run = [p]
        const cap = d.index ? 40 : 30
        while (rest[k + 1] && isShort(rest[k + 1]) && run.length < cap) run.push(rest[++k])
        if (!(run.length === 1 && !d.index && d.n != null)) {
          const lines = run.map((r) => [r.en, r.zhText].filter(Boolean).join('  \n'))
          const t = d.index ? `${label}·${++pn} ${clip(plain(run[0].en || run[0].zhText), 22)} — ${clip(plain(run.at(-1).en || run.at(-1).zhText), 22)}` : `${label}·${++pn} ${clip(plain(run[0].zhText || run[0].en), 34)}`
          chainAdd({ kind: 'list', num: `${label}·${pn}`, title: t, body: lines.join('\n\n'), pairs: run.map((r) => r.i), from: run[0].from, to: run.at(-1).to })
          lastTable = null
          continue
        }
      }
      // a paragraph cut by a page: join it to the Card before (same section, no heading between)
      const prev = chainTail
      if (prev && prev.kind === 'p' && !endsSentence(prev.enTail || '') && prev.enTail && p.en && startsLower(p.en)) {
        prev.enTail = p.en; prev.en += ' ' + p.en; prev.zh += (p.zhText || '')
        prev.body = [prev.en, prev.zh].filter(Boolean).join('\n\n')
        prev.pairs.push(p.i); prev.to = p.to; prev.joined = (prev.joined || 0) + 1
        continue
      }
      lastTable = null
      const num = `${label}·${++pn}`
      chainAdd({ kind: 'p', num, title: `${num} ${clip(firstSentence(p.zhText || p.en), 34)}`, body: both(p), en: p.en || '', zh: p.zhText || '', enTail: p.en || '', pairs: [p.i], from: p.from, to: p.to })
    }
    flushImages()
    for (const im of pendingImgs) {
      const sha = art(im.path)
      if (sha && d.n == null) chainAdd({ kind: 'figure', title: `${label} 插图`, body: `![插图](artifact:${sha})`, pairs: [im.i], from: im.from, to: im.to })
    }
    chains[d.key] = chain
  }
  // a glyph image inside the text points to its artifact
  const glyphs = (b) => b.replace(/!\[([^\]]*)\]\((?!artifact:)([^)\s]+)\)/g, (m, alt, p) => (art(p) ? `![${alt}](artifact:${art(p)})` : m))
  for (const n of nodes) { n.body = glyphs(n.body); delete n.en; delete n.zh; delete n.enTail; n.body = escapeLinks(n.body); if (n.title.length > 200) n.title = n.title.slice(0, 199) + '…' }
  return nodes
}

/** What the plan left out: source blocks in no Card (headings that are ornaments and images aside). */
export function unplaced(pairs, nodes) {
  const used = new Set(nodes.flatMap((n) => n.pairs))
  return pairs.filter((p) => !used.has(p.i) && p.t !== 'img' && !(p.t === 'h' && isHeadingDeco(p.en || p.zhText)))
}

if (import.meta.main) {
  const { work } = args('usage: node plan.mjs <key> [--work <dir>]')
  if (!has(work, 'divisions.json')) { console.error(`write ${work}/divisions.json first (see SKILL.md, step 2)`); process.exit(2) }
  const pairs = read(work, 'pairs.json')
  const ART = read(work, 'artifacts.json')
  const store = path.join(path.dirname(ARCHIVE_DB), 'artifacts')
  const sizeOf = Object.fromEntries(fs.readdirSync(store).filter((f) => !f.endsWith('.json')).map((f) => [f.split('.')[0], f]))
  const ORN = new Set(Object.entries(ART).filter(([, sha]) => sizeOf[sha] && fs.statSync(path.join(store, sizeOf[sha])).size < 2000).map(([name]) => name))
  const nodes = buildPlan(pairs, read(work, 'divisions.json'), ART, ORN)
  write(work, 'plan.json', nodes)
  const kinds = {}
  for (const n of nodes) kinds[n.kind] = (kinds[n.kind] || 0) + 1
  const left = unplaced(pairs, nodes)
  const imgs = pairs.filter((p) => p.t === 'img')
  const usedImgs = new Set(nodes.flatMap((n) => n.pairs))
  console.log(JSON.stringify({ nodes: nodes.length, ...kinds, joinedPageSplits: nodes.filter((n) => n.joined).length, figuresMissingImage: nodes.filter((n) => n.missingImg).length, imagesUsed: imgs.filter((p) => usedImgs.has(p.i)).length, images: imgs.length, ornaments: imgs.filter((p) => ORN.has(p.path.split('/').pop())).length, unplaced: left.length }))
  for (const p of left.slice(0, 20)) console.log('unplaced', p.from, p.t, clip(p.en || p.zhText, 60))
  const notesNoMark = nodes.filter((n) => n.kind === 'note' && !new RegExp(`\\^\\s*\\{\\s*${n.mark.replace(/[*]/g, '\\*')}\\s*\\}|[¹²³⁴⁵⁶⁷⁸⁹]`).test(nodes.find((h) => h.id === n.parent).body)).length
  console.log(JSON.stringify({ notesWhoseHostShowsNoMark: notesNoMark }))
}
