// Step 2. Parse the bilingual Markdown into English/Chinese pairs.
// usage: node parse.mjs <key> [--work <dir>]   (reads config.json, writes pairs.json)
// A pair is one source block with its translation: {t, from, to, en, zhText, mark?, same?, path?}.
// t: h heading, p paragraph, note footnote, cap figure caption, tcap table caption, table, img image.
import fs from 'node:fs'
import { args, read, write, isZh } from './lib.mjs'

const IMG = /!\[[^\]]*\]\(([^)]+)\)/g
const NOTE = /^(?:\$\s*\^\s*\{\s*([0-9a-z*†‡]{1,3})\s*\}\s*\$|\^\{([0-9]{1,3})\}|([¹²³⁴⁵⁶⁷⁸⁹⁰]+))\s*/
const CAPTION = /(^|\n)(Figure\s|Fig\.\s|Plate\s|图\s*[0-9]|图版\s)/
const TABLECAP = /^(Table\s+[0-9]|表\s*[0-9])/i

// a note in Latin letters is the Chinese twin when it carries Chinese punctuation (`*Asterius Amas. Or.* 3 (PG 40.209)。`)
const noteZh = (t) => isZh(t) || /[。，；：]/.test(t)
function noteMark(t) {
  const m = t.match(NOTE)
  const sup = { '¹': '1', '²': '2', '³': '3', '⁴': '4', '⁵': '5', '⁶': '6', '⁷': '7', '⁸': '8', '⁹': '9', '⁰': '0' }
  return m[1] || m[2] || [...m[3]].map((c) => sup[c]).join('')
}

export function parseSource(source) {
  // page marks of the OCR pipeline (`<!-- PDF page 3 -->`) are no text of the source: read them as blank lines
  const lines = source.split(/\r?\n/).map((l) => (/^\s*<!--.*-->\s*$/.test(l) ? '' : l))
  // ---------- 1. blocks (MinerU's <details> image descriptions are blocks of their own) ----------
  const blocks = []
  for (let i = 0; i < lines.length; i++) {
    if (!lines[i].trim()) continue
    const start = i
    const buf = []
    if (lines[i].startsWith('<details')) {
      while (i < lines.length && !lines[i].includes('</details>')) buf.push(lines[i++])
      buf.push(lines[i])
      blocks.push({ type: 'details', from: start + 1, to: i + 1, text: buf.join('\n') })
      continue
    }
    while (i < lines.length && lines[i].trim()) {
      if (lines[i].startsWith('<details') && buf.length) { i--; break }
      buf.push(lines[i++])
    }
    blocks.push({ from: start + 1, to: start + buf.length, text: buf.join('\n') })
  }

  // ---------- 2. typed items ----------
  const items = []
  for (const b of blocks) {
    if (b.type === 'details') continue // MinerU's description of an image, not the book's text
    // An image on a line of its own is a figure (an item of its own). An image on a line with text is a
    // glyph inside the text (a hieroglyphic name): it stays in the text, where plan.mjs points it to its artifact.
    const imgs = []
    const text = b.text.split('\n').map((line) => {
      if (!line.includes('![')) return line
      if (line.replace(IMG, '').replace(/\\\s*$/, '').trim()) return line
      for (const m of line.matchAll(IMG)) imgs.push(m[1])
      return ''
    }).join('\n').replace(/\\\s*$/gm, '').replace(/\n{2,}/g, '\n').trim()
    for (const p of imgs) items.push({ t: 'img', path: p, from: b.from, to: b.to })
    if (!text) continue
    const base = { from: b.from, to: b.to, text, zh: isZh(text) }
    // a page's notes the OCR glued under the last lines of a paragraph (no blank line between them):
    // the lines before the first note line are the paragraph's, the rest are notes; a head that is itself
    // the run's previous note printed bare (`52 Quibusdam…` before `$^{53}$`) is a note too
    const ls = text.split('\n')
    const k = ls.findIndex((l, j) => j > 0 && NOTE.test(l) && !/^\$\^\{[^}]*\}\$\s*$/.test(l))
    if (k > 0 && !NOTE.test(ls[0]) && !/^#{1,6}\s|^<table/i.test(text)) {
      const head = ls.slice(0, k).join('\n'), next = noteMark(ls[k])
      const bare = head.match(/^(\d{1,3})\s+\S/)
      if (bare && /^\d+$/.test(next) && +bare[1] === +next - 1) items.push({ ...base, text: head, zh: isZh(head), t: 'note', mark: bare[1] })
      else items.push({ ...base, text: head, zh: isZh(head), t: 'p', glued: true })
      const parts = []
      for (const line of ls.slice(k)) { if (NOTE.test(line)) parts.push(line); else parts[parts.length - 1] += '\n' + line }
      for (const t of parts) items.push({ ...base, text: t, zh: noteZh(t), t: 'note', mark: noteMark(t) })
      continue
    }
    if (/^#{1,6}\s/.test(text)) items.push({ ...base, t: 'h', level: text.match(/^#+/)[0].length, text: text.replace(/^#+\s*/, '').trim() })
    else if (/^<table/i.test(text)) items.push({ ...base, t: 'table' })
    else if (NOTE.test(text) && !/^\$\^\{[^}]*\}\$\s*$/.test(text)) {
      // one block may hold several notes, one per line that opens on a note mark
      const parts = []
      let tail = null
      for (const line of text.split('\n')) {
        // a line of body text the OCR glued after the notes: no mark opens it, and it carries a later note's mark
        const top = Math.max(0, ...parts.map((x) => +noteMark(x) || 0))
        const later = [...line.matchAll(/\$\^\{\s*(\d{1,3})\s*\}\$/g)].some((m) => +m[1] > top)
        if (tail !== null) tail += '\n' + line
        else if (parts.length && !NOTE.test(line) && later && /^[A-Z“"\p{Script=Han}]/u.test(line)) tail = line
        else if (NOTE.test(line) || !parts.length) parts.push(line); else parts[parts.length - 1] += '\n' + line
      }
      for (const t of parts) items.push({ ...base, text: t, zh: noteZh(t), t: 'note', mark: noteMark(t) })
      if (tail !== null) items.push({ ...base, text: tail, zh: isZh(tail), t: 'p', gluedTail: true })
    } else if (CAPTION.test(text)) items.push({ ...base, t: 'cap' })
    else if (TABLECAP.test(text)) items.push({ ...base, t: 'tcap' })
    else items.push({ ...base, t: 'p' })
  }

  // a glued paragraph's translation is glued to the translated notes in the same way: it goes up beside the
  // English paragraph, so the English notes and the Chinese notes stand as one run and pair by number
  for (let i = 0; i < items.length; i++) {
    if (!items[i].glued || items[i].zh) continue
    let j = i + 1
    while (j < items.length && items[j].t === 'note' && !items[j].zh) j++
    if (j > i + 1 && items[j]?.glued && items[j].zh) items.splice(i + 1, 0, ...items.splice(j, 1))
  }

  // a paragraph glued after the English notes waits until the Chinese notes have passed, so both runs pair
  // by number and the paragraph pairs with its glued translation
  for (let i = 0; i < items.length; i++) {
    if (!items[i].gluedTail || items[i].zh) continue
    let j = i + 1
    while (j < items.length && items[j].t === 'note' && items[j].zh) j++
    if (j > i + 1 && items[j]?.gluedTail && items[j].zh) { const [x] = items.splice(i, 1); items.splice(j - 1, 0, x); i = j - 1 }
  }

  // ---------- 3. pair each English block with the Chinese block after it ----------
  const canon = (s) => s.normalize('NFKC').replace(/。/g, '.').replace(/、/g, ',').replace(/[\s'"“”‘’\\]/g, '')
  const pairs = []
  for (let i = 0; i < items.length; i++) {
    const a = items[i]
    if (a.t === 'img') { pairs.push(a); continue }
    if (a.t === 'note' && a.zh && pairs.length && pairs[pairs.length - 1].t === 'p' && pairs[pairs.length - 1].en && !pairs[pairs.length - 1].zhText && !(items[i + 1] && items[i + 1].t === 'note' && !items[i + 1].zh)) {
      // a translated paragraph that opens on a note mark
      const prev = pairs[pairs.length - 1]; prev.zhText = a.text; prev.to = a.to; continue
    }
    if (a.t === 'note') {
      // a run of notes: English notes, then their translations; pair them by note mark in order
      let j = i
      while (j < items.length && items[j].t === 'note') j++
      const run = items.slice(i, j)
      const zhs = run.filter((x) => x.zh)
      const used = new Set()
      for (const x of run) {
        if (x.zh) continue
        const k = zhs.findIndex((z, n) => !used.has(n) && z.mark === x.mark)
        const same = run.find((z) => z !== x && !used.has('s' + run.indexOf(z)) && z.mark === x.mark && !z.zh && run.indexOf(z) > run.indexOf(x) && canon(z.text) === canon(x.text))
        if (k >= 0) { used.add(k); pairs.push({ ...x, en: x.text, zhText: zhs[k].text, to: Math.max(x.to, zhs[k].to) }) }
        else if (x._twin) continue
        else if (same) { same._twin = true; pairs.push({ ...x, en: x.text, zhText: '', same: true }) }
        else pairs.push({ ...x, en: x.text, zhText: '' })
      }
      zhs.forEach((z, n) => { if (!used.has(n)) pairs.push({ ...z, en: '', zhText: z.text }) })
      i = j - 1
      continue
    }
    const b = items[i + 1]
    // a heading printed twice in a row is its own translation (a name: `3.2.2 Nājid b. Muslim`); shown once like a citation
    if (b && b.t === a.t && a.t !== 'img' && (a.t !== 'h' || (!a.zh && b.level === a.level && b.from - a.to <= 2)) && canon(a.text) === canon(b.text)) {
      // the translation keeps the original as it is (a citation): show it once
      pairs.push({ ...a, en: a.text, zhText: '', to: b.to, same: true })
      i++
    } else if (!a.zh && b && b.zh && b.t === a.t && !(a.t === 'note' && b.mark !== a.mark)) {
      pairs.push({ ...a, en: a.text, zhText: b.text, to: b.to })
      i++
    } else if (!a.zh && b && b.zh && ['p', 'cap', 'tcap', 'note'].includes(a.t) && ['p', 'cap', 'tcap', 'note'].includes(b.t)) {
      pairs.push({ ...a, en: a.text, zhText: b.text, to: b.to })
      i++
    } else if (a.zh) pairs.push({ ...a, en: '', zhText: a.text })
    else pairs.push({ ...a, en: a.text, zhText: '' })
  }
  return pairs
}

if (import.meta.main) {
  const { work } = args('usage: node parse.mjs <key> [--work <dir>]')
  const config = read(work, 'config.json')
  const pairs = parseSource(fs.readFileSync(config.sourcePath, 'utf8'))
  write(work, 'pairs.json', pairs)
  const count = {}
  for (const p of pairs) count[p.t] = (count[p.t] || 0) + 1
  console.log(JSON.stringify({ pairs: pairs.length, ...count, enOnlyParagraphs: pairs.filter((p) => p.t === 'p' && !p.zhText).length, zhOnlyParagraphs: pairs.filter((p) => p.t === 'p' && !p.en).length }))
}
