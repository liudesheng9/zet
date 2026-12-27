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
const SUP = { 0: '⁰', 1: '¹', 2: '²', 3: '³', 4: '⁴', 5: '⁵', 6: '⁶', 7: '⁷', 8: '⁸', 9: '⁹' }
/** A note's mark in the text: `$^{12}$` (also inside `$^{11,12,13}$`), HTML `<sup>12</sup>` (in tables), pandoc `^12^`, or Unicode superscripts `¹²` standing alone (not part of `¹²³`). */
export const markRe = (mark, bare = false) => {
  const sup = /^\d{1,3}$/.test(mark) ? [...mark].map((c) => SUP[c]).join('') : null
  // bare (numberedNotes only): a plain number glued to a word, `land,57 but` / `土地，57但`; never after a digit or a space
  const glued = bare && sup ? `|(?<=[A-Za-z\u3400-\u9fff][.,;:'’”)，。；：）]?)${mark}(?![0-9])` : ''
  // a mark may share its braces with the next notes of a run: `$^{8,9}$`; a superscript after a unit (`6.74 m²`, `2 km²`) is no mark
  const list = sup ? `(?:\\d{1,3}\\s*,\\s*)*${mark}(?:\\s*,\\s*\\d{1,3})*` : mark.replace(/[*]/g, '\\*')
  return new RegExp(`(\\^\\s*\\{\\s*${list}\\s*\\})|(<sup>\\s*${list}\\s*</sup>)|(\\^${mark.replace(/[*]/g, '\\*')}\\^)${sup ? `|(?<![⁰¹²³⁴-⁹]|\\d\\s?[kcdm]?m)${sup}(?![⁰¹²³⁴-⁹])` : ''}${glued}${mark === '*' ? '|\\\\\\*' : ''}`)
}
/** A numbered verse, not a note: half-lines set apart by a run of spaces, or short indented lines (`us,\n    whom God`). */
export const isVerse = (en) => { const t = (en || '').trim(), ls = t.split('\n'); return /\S {3,}\S/.test(ls[0]) || (ls.length > 1 && /\n {2,}\S/.test(t) && ls.every((l) => l.trim().length < 80)) }
const endsSentence = (s) => /[.!?:;'"’”)\]]\s*$/.test(plain(s).trim()) || /\$\s*$/.test(s.trim())
const startsLower = (s) => /^[a-z(]/.test(plain(s).trim())
/** `[[` in copied text would be read as a Link: store it as entities, which render the same. */
export const escapeLinks = (body) => body.replace(/\\\[\\\[/g, '\\[&#91;').replace(/\\\]\\\]/g, '\\]&#93;').replace(/\[\[/g, '[&#91;').replace(/\]\]/g, ']&#93;')

/** spec = divisions.json: {title: {en, zh}, titlePageEnd, divisions: [{key, kind, from, to, n?, label?, en?, zh?, title?}]} */
/** ORN: file names of ornament images (a few hundred bytes: flourishes at a heading), left out. SIZE: image file name -> bytes. */
export function buildPlan(pairs, spec, ART, ORN = new Set(), SIZE = {}) {
  pairs.forEach((p, i) => (p.i = i))
  // spec.dropCaps: a decorated initial printed as an image (a small file, under 16 KB) right after a heading,
  // before the first paragraph (a long one: a table's caption is short).
  // When the text lost the letter (`fter losing` under an A), the image is glued to the paragraph's start as a
  // glyph; when the text has the letter (`There is` under a T), the image is an ornament and is left out.
  if (spec.dropCaps) {
    for (let i = 0; i + 1 < pairs.length; i++) {
      const im = pairs[i], p = pairs[i + 1]
      if (im.t !== 'img' || p.t !== 'p' || !p.en || p.en.length < 200 || !(SIZE[im.path.split('/').pop()] < 16000) || (i > 0 && pairs[i - 1].t !== 'h')) continue
      if (/^[a-z]/.test(p.en)) { p.en = `![](${im.path})${p.en}`; p.extra = [...(p.extra || []), i] }
      else ORN.add(im.path.split('/').pop())
      im.dropCap = true
    }
  }
  const art = (p) => ART[p.split('/').pop()]
  const nodes = []
  let seq = 0
  const add = (n) => { n.id = 'n' + (++seq); nodes.push(n); return n }
  let prevTop = null // previous top-line node
  let partNode = null
  const chains = {}   // division key -> its chain nodes, for endnotes (kind notes)
  const heads = {}    // division key -> its division and section Cards: a heading may carry a note's mark
  // A block belongs to the narrowest division that holds it: an inset (plates bound inside a chapter)
  // takes its lines out of the division around it.
  const owner = pairs.map((p) => spec.divisions.filter((x) => p.from >= x.from && p.from <= x.to).sort((a, b) => (a.to - a.from) - (b.to - b.from))[0]?.key)

  for (const raw of spec.divisions) {
    const d = { ...raw, part: raw.kind === 'part', index: raw.kind === 'index', plates: raw.kind === 'plates', n: raw.kind === 'chapter' ? raw.n : undefined }
    const ps = pairs.filter((p) => owner[p.i] === d.key && !p.dropCap)
    // ---------- the division Card ----------
    let head
    if (d.part) {
      head = add({ kind: 'part', parent: prevTop ? prevTop.id : 'ROOT', edge: 'direct', title: `${d.label} ${d.zh}`.trim(), body: d.verbatim ? ps.map(both).join('\n\n') : [d.en, d.zh].filter(Boolean).join('\n\n'), pairs: ps.map((p) => p.i), from: d.from, to: d.to, division: d.key })
      prevTop = head; partNode = head
      continue
    }
    let label = d.label
    let body, title
    let rest = ps
    // spec.chapterHeader: a print that opens each chapter on the book's running header (an Oxford Scholarship
    // Online chapter PDF: book title, author, print date, ISBN, DOI). That header, up to the next heading, is the
    // first Card of the division's chain, so the division's own title heading leads it.
    let printHead = []
    if (spec.chapterHeader && d.kind !== 'front' && d.kind !== 'part' && rest[0]?.t === 'h' && plain(rest[0].en || '').trim().replace(/-+/g, '-') === spec.chapterHeader.replace(/-+/g, '-')) {
      let j = 1
      while (j < rest.length && rest[j].t !== 'h') j++
      printHead = rest.slice(0, j); rest = rest.slice(j)
    }
    if (d.n != null) {
      // chapter: number decoration, English title heading(s), Chinese title heading(s), author line(s)
      const hs = []
      // d.numberLine: the division's number printed as a plain line above its title (`MORE-TO-KNOW IV`)
      const numberLines = new Set()
      if (d.numberLine && rest[0]?.t === 'p' && rest[1]?.t === 'h') { numberLines.add(rest[0]); hs.push(rest[0]); rest = rest.slice(1) } else
      // a chapter number printed as a bare line (`4`) is its number heading
      if (rest.length && rest[0].t === 'p' && !rest[0].zhText && /^\d{1,2}$/.test((rest[0].en || '').trim())) { hs.push(rest[0]); rest = rest.slice(1) }
      // a chapter heading the source broke in two: its first line a paragraph (`CHAPTER IX.—That to give…`), the rest a heading
      else if (rest[0]?.t === 'p' && /^chapter\s+[ivxlc0-9]+\b/i.test((rest[0].en || '').trim()) && rest[1]?.t === 'h') { hs.push(rest[0], rest[1]); rest = rest.slice(2) }
      while (rest.length && (rest[0].t === 'h' || rest[0].t === 'img') && hs.filter((h) => h.t === 'h').length < 6) {
        const h = rest[0]
        if (h.t === 'img') { rest = rest.slice(1); continue }
        // stop at a section heading: the title headings come first, the Chinese title closes them
        // (d.titleHeadings: the title is broken across that many headings, `ADMINISTRATIVE THEORY` / `AND PRACTICE`)
        const titles = hs.filter((x) => !isChapterNumber(x.en || x.zhText) && !isHeadingDeco(x.en || x.zhText)).length
        if (hs.some((x) => x.zhText && !isChapterNumber(x.en || x.zhText)) && !isHeadingDeco(h.en || h.zhText) && !(d.titleHeadings && titles < d.titleHeadings)) break
        hs.push(h); rest = rest.slice(1)
      }
      const titleHs = hs.filter((h) => !isHeadingDeco(h.en || h.zhText) && !isChapterNumber(h.en || h.zhText) && !numberLines.has(h))
      const authors = []
      // d.authorLines: that many lines after the title form the author block (a translated subtitle, then the author)
      if (d.authorLines) while (rest.length && rest[0].t === 'p' && authors.length < d.authorLines) { authors.push(rest[0]); rest = rest.slice(1) }
      while (!d.authorLines && rest.length && rest[0].t === 'p' && !rest[0].zhText && rest[0].en.length < 60) { authors.push(rest[0]); rest = rest.slice(1) }
      const named = authors.length
      // spec.authorLine (an edited volume): the line after the title names the chapter's author, translated or not
      if (spec.authorLine && !d.authorLines && !authors.length && rest[0]?.t === 'p' && (rest[0].en || '').length < 160) {
        authors.push(rest[0]); rest = rest.slice(1)
        // a subtitle printed as a paragraph (`Myths and Realities` / `神话与现实`) and the untranslated name after it
        while (rest.length && rest[0].t === 'p' && !rest[0].zhText && rest[0].en.length < 60 && !/[.。!?]$/.test(rest[0].en.trim()) && authors.length < 4) { authors.push(rest[0]); rest = rest.slice(1) }
      }
      // … or, after an untranslated name, the line that names its place (short, ending no sentence)
      if (spec.authorLine && !d.authorLines && named && authors.length === named && rest[0]?.t === 'p' && (rest[0].en || '').length < 160 && (rest[0].zhText || '').length < 100 && !/[.。!?！？]['"”’]?$/.test((rest[0].en || rest[0].zhText || '').trim())) { authors.push(rest[0]); rest = rest.slice(1) }
      // a chapter whose heading the source lost takes its title from divisions.json (en, zh, note: where it comes from)
      // d.subtitle: the last title heading is a subtitle, joined with a colon (`Power and Money on the Ḥajj: Connections…`)
      const enT = (d.subtitle ? titleHs.map((h) => h.en).filter(Boolean).join(': ') : titleHs.map((h) => h.en).filter(Boolean).join(' ')) || d.en || ''
      // Chinese halves of a broken heading join without a space
      const zhT = (d.subtitle ? titleHs.map((h) => h.zhText).filter(Boolean).join('：') : titleHs.map((h) => h.zhText).filter(Boolean).reduce((a, t) => (a && /[\u3400-\u9fff，、；：]$/.test(a) && /^[\u3400-\u9fff]/.test(t) ? a + t : [a, t].filter(Boolean).join(' ')), '')) || d.zh || ''
      // the number is in the title already: 第 1 章　景观 -> 景观, Chapter 1. The Landscape -> The Landscape
      // the number the chapter Card already gives goes: `第 2 章 …`, or a bare `2 二元对立之外…`
      title = d.title || `第 ${d.n} 章 ${zhT.replace(/^第\s*[0-9一二三四五六七八九十百]{1,4}\s*章[\s　:：.—–]+/, '').replace(new RegExp(`^${d.n}[\\s　.:：]+(?=\\D)`), '').replace(/^chapter\s+[ivxlc0-9]+\.?\s*[—–-]+\s*/i, '') || enT.replace(/^chapter\s+\S+?[.:]?\s+/i, '')}`.replace(/\s*\$\^\{[^}]*\}\$/g, '') // a note mark stays in the body only
      // the book's own number heading (`Chapter I`, `第一章`) when it has one, else the bare number
      const numHs = hs.filter((h) => isChapterNumber(h.en || h.zhText) || numberLines.has(h)).flatMap((h) => [h.en, h.zhText]).filter(Boolean).map((t) => `**${t}**`)
      // no bare number when the division names itself (a preface) or, with spec.numberInTitle, the title carries it (`CHAPTER IX.—That…`)
      const own = (d.title && (!d.n || new RegExp(`^${d.n}\\b`).test(enT))) || (spec.numberInTitle && /^chapter\s+[ivxlc0-9]+\b/i.test(enT))
      body = [...(numHs.length ? numHs : own ? [] : [`**${d.n}**`]), enT && `**${enT}**`, zhT && `**${zhT}**`, authors.map((a) => [a.en, a.zhText].filter(Boolean).join('\n\n')).join('\n\n'), !titleHs.length && d.note].filter(Boolean).join('\n\n')
      label = d.label || String(d.n)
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
      // a bare number heading (`APPENDIX 1` / `附录一`) takes the title heading after it too
      const bareNo = (x) => /^(appendix|part|book)\s+([0-9]{1,2}|[ivxl]{1,6}|[a-z])$|^附录\s*[0-9一二三四五六七八九十]{1,3}$/i.test(plain(x.en || x.zhText).trim())
      while (rest.length && rest[0].t === 'h' && !(hs.length && (d.kind === 'notes' || (hs.some((x) => x.zhText) && !hs.every(bareNo))))) { hs.push(rest[0]); rest = rest.slice(1) }
      const enT = hs.map((h) => h.en).filter(Boolean).join(' ')
      const zhT = hs.map((h) => h.zhText).filter(Boolean).join(' ')
      title = d.title ? d.title : d.plates ? `图版 ${zhT}`.replace('图版 图版', '图版') : (zhT.startsWith(d.label) ? zhT : `${d.label} ${zhT}`.trim()).replace(/\s*\$\^\{[^}]*\}\$/g, '') // a note mark stays in the body only
      body = [enT && `**${enT}**`, zhT && `**${zhT}**`].filter(Boolean).join('\n\n') || `**${d.label}**`
      head = add({ kind: 'division', parent: prevTop ? prevTop.id : 'ROOT', edge: 'direct', title, body, pairs: hs.map((p) => p.i), from: d.from, to: d.to, division: d.key })
      prevTop = head
      label = d.plates ? '图版' : d.label
    }

    // ---------- the body of the division ----------
    heads[d.key] = [head]
    let section = null   // current section head node
    let chainTail = null // last chain node of the current section (or of the opening chain)
    let pn = 0           // paragraph number in the division
    const chain = []     // chain nodes of the whole division, for note and figure attachment
    let pendingImgs = []
    let lastTable = null
    let pageStart = 0    // chain index where the current page begins (after the last note run)
    let afterNotes = false
    const usedMarks = new Set()
    const noteHosts = {} // mark -> [{ text, host }]: a note the source prints twice goes where its first print went
    let lastNote = null
    const forward = []  // figures on a fallback host, waiting for a later paragraph that cites them
    // in a notes division: the division (or list of divisions) whose paragraphs carry the current section's marks.
    // A notes list under one heading (`NOTES` / `注释`, a paper's endnotes) is mapped by that heading, which opens the division.
    let noteTarget = d.kind === 'notes' ? (d.sections?.[plain(head.body.split('\n')[0].replace(/^\*\*|\*\*$/g, '')).trim()] ?? null) : null

    const chainAdd = (n) => {
      if (chainTail) { n.parent = chainTail.id; n.edge = 'direct' }
      else if (section) { n.parent = section.id; n.edge = 'direct' }
      else { n.parent = head.id; n.edge = 'side' }
      add(n); chainTail = n; chain.push(n)
      if (afterNotes) { pageStart = chain.length - 1; afterNotes = false }
      // a figure no earlier paragraph cites moves to one of the next three that does (written after it)
      for (const fw of [...forward]) {
        if (n.kind === 'p' && fw.re.test(n.body)) { fw.n.parent = n.id; if (fw.retitle) fw.n.title = fw.retitle(n); nodes.splice(nodes.indexOf(fw.n), 1); nodes.push(fw.n); forward.splice(forward.indexOf(fw), 1) }
        else if (--fw.left <= 0) forward.splice(forward.indexOf(fw), 1)
      }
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
    const findHostForMark = (mark, bare = false, pageOnly = false) => {
      const re = markRe(mark, bare)
      for (let k = chain.length - 1; k >= Math.max(0, pageStart); k--) if (re.test(chain[k].body)) return chain[k]
      if (pageOnly) return null
      // a mark met before in this division means page-local numbering: never look onto an earlier page
      if (!usedMarks.has(mark)) for (let k = Math.max(0, pageStart) - 1, seen = 0; k >= 0 && seen < 6; k--, seen++) if (re.test(chain[k].body)) return chain[k]
      return null
    }
    // a caption's own number: `Figure 2.1`, `FIGURE 2.1`, `Plate IV`, `MAP 3.2` (maps are cited as maps, `地图 3.2`)
    const figRefs = (cap) => { const m = plain(cap).match(/(Figure|Fig\.|Plate|Map)\s+([0-9IVXLivxl]+(?:\.[0-9]+)?)/i); return m ? { map: /^map$/i.test(m[1]), n: m[2] } : null }
    const figRe = (ref) => {
      const esc = ref.n.replace('.', '\\.')
      const word = ref.map ? '(Maps?|地图)' : '(Figs?\\.|Figures?|(?<!地)图)'
      return new RegExp(`${word}\\s*(?:[0-9.]+\\s*(?:,|and|与|、|–|-)\\s*)*${esc}(?![0-9]|\\.[0-9])`, 'i')
    }
    const findHostForFig = (ref) => {
      if (!ref) return null
      const re = figRe(ref)
      for (let k = chain.length - 1, seen = 0; k >= 0 && seen < 20; k--, seen++) if (re.test(chain[k].body)) return chain[k]
      // a heading may cite it (`# The Arabian Peninsula (Map 2.1)`)
      return [...heads[d.key]].reverse().find((h) => re.test(h.body)) || null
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
    if (printHead.length) {
      const lines = printHead.filter((p) => p.t !== 'img').map((p) => [p.en, p.zhText].filter(Boolean).join('  \n'))
      chainAdd({ kind: 'list', num: `${label}·0`, title: `${label}·0 页眉：${spec.chapterHeader}`, body: lines.join('\n\n'), pairs: printHead.map((p) => p.i), from: printHead[0].from, to: Math.max(...printHead.map((p) => p.to)) })
    }
    // A block of several footnotes with no blank line between them (`12 D. Bonneau…\n13 Ibid. 184…`, or
    // `$^{58}$ …\n$^{59}$ …`) is one note a number, when its lines open on consecutive numbers.
    {
      const lead = (l) => { const m = l.match(/^\s*(?:\$\^\{(\d{1,3})\}\$|(\d{1,3})\\?\.?\s)/); return m ? +(m[1] || m[2]) : null }
      // lines before the first number are the tail of a note a page cut (`Age of Iran (London…` / `$^{76}$ …`)
      const ownLine = new Set(rest.flatMap((p) => [p.en, p.zhText].flatMap((t) => (t || '').split('\n').map(lead).filter((n) => n != null))))
      const split = (text) => {
        const out = [], pre = []
        // two notes printed on one line (`$^{26}$ Spufford… 137. $^{27}$ Spufford… 251.`) are cut at the next number's mark,
        // unless that number opens a line of its own in the division (then the mark is in body text glued to the note)
        const lines = []
        for (let line of (text || '').split('\n')) {
          let n = lead(line)
          while (n != null) {
            const at = line.indexOf(` $^{${n + 1}}$ `)
            if (at < 0 || ownLine.has(n + 1)) break
            lines.push(line.slice(0, at)); line = line.slice(at + 1); n++
          }
          lines.push(line)
        }
        for (const line of lines) {
          const n = lead(line)
          if (n != null && (!out.length || n === out.at(-1).no + 1)) out.push({ no: n, lines: [line] })
          else if (out.length) out.at(-1).lines.push(line)
          else pre.push(line)
        }
        if (!out.length) return null
        out.pre = pre.join('\n').replace(/\\$/, '')
        return out
      }
      const supMark = (t) => (t.match(/^\$\^\{(\d{1,3})\}\$/) || [])[1]
      // a stray Chinese note line goes to the nearest note of its number that has no Chinese; the rest stay a Chinese-only Card
      const pairStrays = (list) => {
        const noOf = (r) => (r.t === 'note' ? r.mark : (plain(r.en || '').trim().match(/^(?:\$\^\{(\d{1,3})\}\$|(\d{1,3})\\?\.?\s)/) || []).slice(1).find(Boolean))
        const drop = new Set()
        list.forEach((q, qi) => {
          if (!q.zhStrays) return
          const left = q.zhStrays.filter((x) => {
            let best = -1
            list.forEach((r, ri) => { if (r !== q && !drop.has(r) && (r.t === 'note' || r.t === 'p') && r.en && !r.zhText && noOf(r) === String(x.no) && (best < 0 || Math.abs(ri - qi) < Math.abs(best - qi))) best = ri })
            if (best < 0) return true
            list[best] = { ...list[best], zhText: x.text }
            return false
          })
          if (!left.length) drop.add(q)
          else list[qi] = { ...q, zhText: left.map((x) => x.text).join('\n'), zhStrays: undefined }
        })
        return list.filter((q) => !drop.has(q))
      }
      if (spec.numberedNotes || rest.some((p) => p.t === 'note')) rest = rest.flatMap((p) => {
        if (p.t !== 'note' && !(p.t === 'p' && spec.numberedNotes)) return [p]
        const en = split(p.en)
        // a Chinese side that translates only the cut tail (no numbered line) is that tail's translation
        const zh = p.zhText ? split(p.zhText) || (en && en.pre ? Object.assign([], { pre: p.zhText }) : null) : []
        if (!en || !zh || (en.length < 2 && !en.pre) || (en.pre && !zh.pre && p.zhText)) return [p]
        const zhBy = Object.fromEntries(zh.map((x) => [x.no, x.lines.join('\n')]))
        const notes = en.map((x) => { const t = x.lines.join('\n'); const sup = supMark(t); return { ...p, en: t, zhText: zhBy[x.no] || '', ...(p.t === 'note' || sup ? { t: 'note', mark: String(x.no) } : {}) } })
        // Chinese note lines no English line of the block has (a reprint whose translation runs a note ahead) are kept
        const nos = new Set(en.map((x) => x.no))
        const zhStrays = zh.filter((x) => !nos.has(x.no)).map((x) => ({ no: x.no, text: x.lines.join('\n').replace(/\\$/, '') }))
        const stray = zhStrays.length ? [{ ...p, t: 'p', en: '', zhText: zhStrays.map((x) => x.text).join('\n'), zhStrays }] : []
        return [...(en.pre ? [{ ...p, t: 'p', en: en.pre, zhText: zh.pre || '', contNote: en[0].no - 1 }] : []), ...notes, ...stray]
      })
      if (rest.some((q) => q.zhStrays)) rest = pairStrays(rest)
    }
    // Footnotes printed English first, then Chinese (`106. …\n107. …\n106. 中…\n107. 中…`), were paired by position:
    // a run of numbered note lines whose numbers disagree is paired again by number.
    if (spec.numberedNotes) {
      const no = (t) => (plain(t || '').trim().match(/^(\d{1,3})\\?\.?\s/) || [])[1]
      const numbered = (p) => p.t === 'p' && (p.en || p.zhText) && (!p.en || no(p.en)) && (!p.zhText || no(p.zhText)) && !isVerse(p.en)
      const out = []
      for (let k = 0; k < rest.length;) {
        let j = k; while (j < rest.length && numbered(rest[j])) j++
        const run = rest.slice(k, j)
        const enNos = run.filter((p) => p.en).map((p) => no(p.en))
        const crossed = run.some((p) => (p.en && p.zhText && no(p.en) !== no(p.zhText)) || (!p.en && p.zhText))
        if (run.length > 1 && crossed && new Set(enNos).size === enNos.length) {
          const en = new Map(), zh = new Map(), order = []
          for (const p of run) {
            if (p.en) { en.set(no(p.en), p); order.push(no(p.en)) }
            if (p.zhText) zh.set(no(p.zhText), p)
          }
          for (const n of zh.keys()) if (!en.has(n)) order.push(n)
          for (const n of order) {
            const a = en.get(n), b = zh.get(n), base = a || b
            out.push({ ...base, en: a ? a.en : '', zhText: b ? b.zhText : '', from: Math.min(base.from, (b || base).from), extra: b && a && b !== a ? [b.i] : [] })
          }
          k = j; continue
        }
        if (j > k) { out.push(...run); k = j } else out.push(rest[k++])
      }
      rest = out
    }
    // A notes zone: a notes division, or a chapter's own endnote section (spec.notesHeading, `Notes`, to the
    // division's end). Its blocks are cut into one note per number: `1 See …\n2 For …\ngraphical …` gives notes 1 and 2,
    // the unnumbered line continuing note 2; the Chinese is cut the same way and paired by number. A block that
    // opens unnumbered continues the note before it (a page cut it).
    const zone = d.kind === 'notes' ? 0 : spec.notesHeading ? rest.findIndex((p) => p.t === 'h' && plain(p.en || '').trim() === spec.notesHeading) : -1
    if (zone >= 0) {
      let next = 1
      let seen = new Set() // numbers met in this section: a source that prints its notes twice starts each again
      const cut = (text, from) => {
        const parts = { pre: [], notes: [] }
        let n = from
        for (const line of (text || '').split('\n')) {
          // continuation lines may be indented (`   2 The reason…`); a number may stand in brackets (`(2) Qirṭās…`, `（2）另见…`, `$^{(28)}$ Loebenstein…`)
          const m = line.match(/^\s*(?:[(（](\d{1,3})[)）]\s*|\$\^\{\((\d{1,3})\)\}\$\s*|(\d{1,3})\\?\.?\s)/)
          const no = m ? +(m[1] || m[2] || m[3]) : null
          if (no != null && ((no >= n && no <= n + 2) || seen.has(no) || (m[1] || m[2]) && no >= n)) { parts.notes.push({ no, lines: [line] }); if (no >= n) n = no + 1 }
          else if (parts.notes.length) parts.notes.at(-1).lines.push(line)
          else parts.pre.push(line)
        }
        return parts
      }
      const tidy = (lines) => lines.join('\n').replace(/\\\s*$/, '').trim()
      const out = rest.slice(0, zone)
      let sec = 0
      const enNos = [new Set()] // the English note numbers of each section
      for (const p of rest.slice(zone)) {
        if (p.t === 'h') { next = 1; seen = new Set(); sec++; enNos[sec] = new Set(); out.push(p); continue }
        if (p.t !== 'p') { out.push(p); continue } // a note the parser found stays as it is
        const en = cut(p.en, next), zh = cut(p.zhText, next)
        if (!en.notes.length) { out.push({ ...p, t: 'p', cont: true }); continue }
        if (en.pre.length) out.push({ ...p, t: 'p', cont: true, en: tidy(en.pre), zhText: tidy(zh.pre) })
        const zhBy = Object.fromEntries(zh.notes.map((x) => [x.no, tidy(x.lines)]))
        // Chinese lines no number claims: the one note's translation when the block holds one note and the Chinese
        // no number at all; otherwise (the translation is out of step with the English) a Chinese-only Card in place
        const nos = new Set(en.notes.map((x) => x.no))
        // a Chinese note whose number no English note of the block has (the translation is a note ahead) is loose too
        const strays = zh.notes.filter((x) => !nos.has(x.no))
        const stray = strays.map((x) => tidy(x.lines))
        const loose = [!en.pre.length && zh.pre.length ? tidy(zh.pre) : '', ...stray].filter(Boolean).join('\n')
        const one = !stray.length && en.notes.length === 1 && !zh.notes.length
        if (loose && one) zhBy[en.notes[0].no] = loose
        for (const x of en.notes) out.push({ ...p, t: 'note', mark: String(x.no), en: tidy(x.lines), zhText: zhBy[x.no] || '' })
        if (loose && !one) out.push({ ...p, t: 'p', en: '', zhText: loose, strays: strays.map((x) => ({ no: x.no, text: tidy(x.lines) })), pre: !en.pre.length && zh.pre.length ? tidy(zh.pre) : '', sec })
        for (const x of en.notes) { seen.add(x.no); enNos[sec].add(x.no) }
        next = Math.max(next, ...en.notes.map((x) => x.no + 1))
      }
      // a stray Chinese note whose number no English note of its section has: the source lost the English, and the
      // Chinese stands as the note (a number the English prints elsewhere is a translation out of step: kept in place)
      rest = out.flatMap((p) => {
        if (!p.strays || !p.strays.every((x, i) => i === 0 || x.no === p.strays[i - 1].no + 1)) { const { strays, pre, sec, ...q } = p; return [q] }
        const { strays, pre, sec, ...q } = p
        const kept = strays.filter((x) => enNos[sec].has(x.no)), lost = strays.filter((x) => !enNos[sec].has(x.no))
        if (!lost.length) return [q]
        const looseText = [pre, ...kept.map((x) => x.text)].filter(Boolean).join('\n')
        return [...(looseText ? [{ ...q, zhText: looseText }] : []), ...lost.map((x) => ({ ...q, t: 'note', mark: String(x.no), en: '', zhText: x.text }))]
      })
      // a Chinese block the parser could not pair with its English block (the two halves break at different lines):
      // each numbered Chinese note in it goes to the English note of its number in the same section that has none
      {
        const NO = /^\s*(?:[(（](\d{1,3})[)）]\s*|\$\^\{\((\d{1,3})\)\}\$\s*|(\d{1,3})\\?\.?\s)/
        const secs = []
        let cur = null
        for (let k = zone; k < rest.length; k++) {
          const q = rest[k]
          if (q.t === 'h') { cur = { notes: new Map(), zh: [] }; secs.push(cur); continue }
          if (!cur) continue
          if (q.t === 'note' && q.en && !q.zhText) cur.notes.set(q.mark, q)
          else if (q.t === 'p' && !q.en && q.zhText) cur.zh.push(q)
        }
        const drop = new Set()
        for (const s of secs) for (const z of s.zh) {
          const parts = []
          for (const line of z.zhText.split('\n')) { const m = line.match(NO); if (m) parts.push({ no: m[1] || m[2] || m[3], lines: [line] }); else if (parts.length) parts.at(-1).lines.push(line); else parts.push({ no: null, lines: [line] }) }
          const left = []
          for (const x of parts) {
            const note = x.no && s.notes.get(x.no)
            if (note && !note.zhText) { note.zhText = tidy(x.lines); note.extra = [...(note.extra || []), z.i] } else left.push(...x.lines)
          }
          if (!left.length) drop.add(z); else if (left.length < z.zhText.split('\n').length) z.zhText = tidy(left)
        }
        rest = rest.filter((q) => !drop.has(q))
      }
    }
    for (let k = 0; k < rest.length; k++) {
      let p = rest[k]
      if (p.t === 'h') {
        if (isHeadingDeco(p.en || p.zhText)) continue
        flushImages()
        const t = p.zhText || p.en
        if (d.kind === 'notes') noteTarget = d.sections?.[plain(p.en || p.zhText).trim()] ?? null
        else if (zone >= 0 && p === rest[zone]) noteTarget = d.key
        section = add({ kind: 'section', parent: head.id, edge: 'side', title: clip(plain(t), 60), body: [p.en && `**${p.en}**`, p.zhText && `**${p.zhText}**`].filter(Boolean).join('\n\n'), pairs: [p.i], from: p.from, to: p.to })
        heads[d.key].push(section)
        chainTail = null; lastTable = null
        continue
      }
      if (p.t === 'img') { if (!ORN.has(p.path.split('/').pop())) pendingImgs.push({ ...p, host: chainTail || chain.at(-1) }); continue }
      // a caption: a cap block, or a numbered line right after an image (`2. Google Earth image of Lahun area.`,
      // `FIGURE 1.1 Emperor Justinian…`, `MAP 2.1 The Arabian Peninsula.`; text read off the image may stand before it)
      const isCap = p.t === 'cap' || (pendingImgs.length && rest[k - 1]?.t === 'img' && p.t === 'p' && /(^|\n)(\d{1,3}[a-z]?\.\s|(figure|fig\.|map|plate)\s+[0-9ivxl]+(\.[0-9]+)?[a-z]?\b)/i.test(plain(p.en || p.zhText || '').trim()))
        // d.imgCaption: in this division every paragraph right after an image is its caption (`Note: … Genealogical tree of …`)
        || (d.imgCaption && pendingImgs.length && rest[k - 1]?.t === 'img' && p.t === 'p')
        // spec.numberedCaptions: a caption is a bare number and a capital (`2 Plan of Sagalassos…`), after its image or after a table printed inside the figure
        || (spec.numberedCaptions && pendingImgs.length && ['img', 'table'].includes(rest[k - 1]?.t) && p.t === 'p' && /^\d{1,3}\s+[A-Z]/.test(plain(p.en || '').trim()))
      if (isCap || (pendingImgs.length && p.t === 'p' && /^(\([a-z]\)|Diagram [IVX]+)$/.test((p.en || '').trim()))) {
        if (!isCap) { pendingImgs.at(-1).label = p.en.trim(); pendingImgs.at(-1).labelPair = p.i; continue }
        const imgs = pendingImgs; pendingImgs = []
        const sha = imgs.map((im) => art(im.path)).filter(Boolean)
        const capEn = p.en, capZh = p.zhText
        const fbody = [...imgs.map((im) => art(im.path) ? `![${clip(plain(capZh || capEn), 40).replace(/[\[\]]/g, '')}${im.label ? ' ' + im.label : ''}](artifact:${art(im.path)})` : null).filter(Boolean), capEn, capZh].filter(Boolean).join('\n\n')
        const n = { kind: 'figure', title: clip(plain(capZh || capEn).replace(/^\([a-z]\)\s*/, ''), 48), body: fbody, pairs: [...imgs, p].flatMap((x) => (x.labelPair != null ? [x.i, x.labelPair] : [x.i])), from: (imgs[0] || p).from, to: p.to, missingImg: imgs.length - sha.length }
        if (d.plates || d.chainFigures) chainAdd(n)
        else {
          const ref = figRefs(capEn || capZh) || (spec.numberedCaptions && /^(\d{1,3})\s/.test(plain(capEn || '').trim()) ? { map: false, n: plain(capEn).trim().match(/^(\d{1,3})/)[1] } : null), cited = findHostForFig(ref)
          const host = cited || chainTail || chain.at(-1)
          if (host) { sideOf(host, n); if (!cited && ref) forward.push({ n, re: figRe(ref), left: 3 }) } else chainAdd(n)
        }
        continue
      }
      // spec.numberedNotes: the book prints its footnotes as numbered lines (`1. ODB, s.v. "Apion."`). Such a
      // line is a note when a paragraph of its page carries the mark; otherwise it stays a paragraph.
      // In a notes division a numbered line is an endnote of the chapter its section names.
      if ((spec.numberedNotes || (d.kind === 'notes' && noteTarget)) && p.t === 'p' && !d.index) {
        // `57. P. Princ. II 42`; numberedNotes "loose" also takes `55 On the evolution…` (marks still `$^{55}$`),
        // and "bare" also a plain-number mark (`land,55 but`)
        const bare = spec.numberedNotes === 'bare' && d.kind !== 'notes'
        const loose = bare || spec.numberedNotes === 'loose'
        const m = plain(p.en || p.zhText || '').trim().match(loose ? /^(\d{1,3})\\?\.?\s/ : /^(\d{1,3})\\?\.\s/)
        // a numbered verse is not a note
        const verse = isVerse(p.en)
        // a note line printed before the paragraph that carries its mark (the page's text runs on after its notes):
        // the next paragraphs past the note run are searched too, and the note waits there for its paragraph
        const ahead = (mark) => {
          const re = markRe(mark, bare)
          for (let j = k + 1, seen = 0; j < rest.length && seen < 3; j++) {
            const q = rest[j]
            // the page may print its notes before a section heading and the marked paragraph after it
            if (q.t !== 'p' || /^\d{1,3}\.?\s/.test(plain(q.en || q.zhText || '').trim())) continue
            seen++
            if (re.test((q.en || '') + '\n' + (q.zhText || ''))) {
              // … unless the number is printed again after that paragraph: then this line is a numbered verse or list
              // line and the real note follows its paragraph
              const again = rest.slice(j + 1, j + 41).some((r) => (r.t === 'note' && r.mark === mark) || (r.t === 'p' && (plain(r.en || r.zhText || '').trim().match(/^(\d{1,3})\.?\s/) || [])[1] === mark))
              return !again
            }
          }
          return false
        }
        if (verse) { /* stays a paragraph */ } else
        if (m && (d.kind === 'notes' || findHostForMark(m[1], bare))) { p = { ...p, t: 'note', mark: m[1], ...(bare ? { bare: true } : {}) }; rest[k] = p }
        else if (m && d.kind !== 'notes' && ahead(m[1])) { p = { ...p, t: 'note', mark: m[1], ahead: true, ...(bare ? { bare: true } : {}) }; rest[k] = p }
      }
      // `\* This is a revised version…`: the author's note to a chapter whose author line ends in `\*` (a bare `* ` is a list bullet)
      if (p.t === 'p' && d.n != null && /^\\\*\s/.test(p.en || '') && /\\\*\s*$/m.test(head.body) && !usedMarks.has('*')) { p = { ...p, t: 'note', mark: '*' }; rest[k] = p }
      if (p.t !== 'note' && rest[k - 1] && rest[k - 1].t === 'note') afterNotes = true
      if (p.t === 'note') {
        // an endnote hangs on the paragraph of its chapter that carries its mark
        // an endnote: the paragraph of its chapter that carries its mark, else a heading that does; a mark found
        // nowhere leaves the note under its own notes section
        const inZone = noteTarget != null
        const endHost = inZone ? [].concat(noteTarget).flatMap((t) => [...((t === d.key ? chain : chains[t]) || []), ...(heads[t] || [])]).find((n) => markRe(p.mark, !!p.bare).test(n.body)) || section || head : null
        // `*`: the author's note, marked on the chapter Card's author line (`Wadād al-Qāḍī, The Oriental Institute\*`)
        const authorNote = p.mark === '*' && d.n != null && /(^|[^*])\*\s*$/m.test(head.body) && !usedMarks.has('*') ? head : null
        const key = plain(p.en || p.zhText || '').replace(/\s+/g, '').slice(0, 60)
        const reprint = key.length > 8 && (noteHosts[p.mark] || []).find((x) => x.text === key)
        const found = endHost || authorNote || (lastTable && (/^[a-z]$/.test(p.mark) || (p.mark === '*' && /\*/.test(lastTable.body))) ? lastTable : null) || (reprint && !findHostForMark(p.mark, !!p.bare, true) ? reprint.host : null) || (p.ahead ? null : findHostForMark(p.mark, !!p.bare))
        const host = found || lastTable || chainTail || chain.at(-1) || section || head
        usedMarks.add(p.mark)
        const noteTitle = (h) => `${h.num ? h.num + ' ' : ''}注 ${p.mark} ${clip(plain(p.zhText || p.en), 30)}`
        lastNote = sideOf(host, { kind: 'note', title: noteTitle(host), body: both(p), pairs: [p.i, ...(p.extra || [])], from: p.from, to: p.to, mark: p.mark, division: d.key, en: p.en || '', zh: p.zhText || '', ...(p.bare ? { bare: true } : {}) })
        ;(noteHosts[p.mark] ??= []).push({ text: key, host })
        if (p.ahead && !found) forward.push({ n: lastNote, re: markRe(p.mark, !!p.bare), left: 3, retitle: noteTitle })
        continue
      }
      if (p.t === 'table' || p.t === 'tcap') {
        if (p.t === 'tcap' && rest[k + 1] && rest[k + 1].t === 'table') {
          // a caption before the table joins it
          const t = rest[k + 1]; k++
          lastTable = chainAdd({ kind: 'table', num: `${label}·${++pn}`, title: `${label}·${pn} ${clip(plain(p.zhText || p.en), 40)}`, body: [p.en, p.zhText, t.en, t.zhText].filter(Boolean).join('\n\n'), pairs: [p.i, t.i], from: p.from, to: t.to })
          continue
        }
        if (p.t === 'table') {
          const prev = chainTail && chainTail.kind === 'p' && chainTail.pairs.length === 1 && [...(pairs[chainTail.pairs[0]].en || '')].length < 120 ? chainTail : null
          lastTable = chainAdd({ kind: 'table', num: `${label}·${++pn}`, title: `${label}·${pn} 表格${prev ? '：' + clip(plain(pairs[prev.pairs[0]].zhText || pairs[prev.pairs[0]].en), 30) : ''}`, body: [p.en, p.zhText].filter(Boolean).join('\n\n'), pairs: [p.i], from: p.from, to: p.to }) // a bilingual table: both
          continue
        }
        // a table caption with no table after it: an ordinary paragraph
      }
      // ---------- paragraphs ----------
      // in a notes division, a line cut by a page from the endnote before it joins that endnote
      // (an unnumbered block that reads as a fresh start, a reprinted list that lost its numbers, stays a paragraph)
      // (only when that note breaks off mid-sentence: a page's body text that runs on above the notes stays a paragraph)
      if (p.t === 'p' && p.contNote && lastNote && lastNote.mark === String(p.contNote) && lastNote.division === d.key && !endsSentence(lastNote.en || '')) {
        lastNote.en += ' ' + p.en; lastNote.zh += (p.zhText || ''); lastNote.body = [lastNote.en, lastNote.zh].filter(Boolean).join('\n\n'); lastNote.pairs.push(p.i); lastNote.to = Math.max(lastNote.to, p.to); lastNote.joined = 1
        continue
      }
      const cutOff = (x) => x.en && ((startsLower(x.en) && !/^(al|el|ibn|bint|b\.)[-‑\s]/.test(plain(x.en).trim())) || !endsSentence(lastNote.en || ''))
      if (lastNote && p.t === 'p' && ((p.cont && rest[k - 1]?.t === 'note' && cutOff(p)) || (d.kind === 'notes' && rest[k - 1]?.t === 'note' && p.en && startsLower(p.en)))) {
        lastNote.en += ' ' + p.en; lastNote.zh += (p.zhText || ''); lastNote.body = [lastNote.en, lastNote.zh].filter(Boolean).join('\n\n'); lastNote.pairs.push(p.i); lastNote.to = p.to; lastNote.joined = 1
        continue
      }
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
      if (!d.noJoin && prev && prev.kind === 'p' && !endsSentence(prev.enTail || '') && prev.enTail && p.en && startsLower(p.en)) {
        prev.enTail = p.en; prev.en += ' ' + p.en; prev.zh += (p.zhText || '')
        prev.body = [prev.en, prev.zh].filter(Boolean).join('\n\n')
        prev.pairs.push(p.i); prev.to = p.to; prev.joined = (prev.joined || 0) + 1
        continue
      }
      lastTable = null
      const num = `${label}·${++pn}`
      chainAdd({ kind: 'p', num, title: `${num} ${clip(firstSentence(p.zhText || p.en), 34)}`, body: both(p), en: p.en || '', zh: p.zhText || '', enTail: p.en || '', pairs: [p.i, ...(p.extra || [])], from: p.from, to: p.to })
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

/** Source lines that stand in no Card body, by verify.mjs's rule: the write would leave them out. A line printed with
 * two notes, which the plan cuts into two Cards, counts as verbatim when each half stands in a Card. */
export function notVerbatim(pairs, nodes) {
  const noImg = (t) => t.replace(/!\[[^\]]*\]\([^)]*\)/g, '')
  const all = noImg(nodes.map((n) => n.body).join('\n').replace(/&#91;/g, '[').replace(/&#93;/g, ']'))
  const miss = []
  for (const p of pairs) {
    if (p.t === 'img' || (p.t === 'h' && isHeadingDeco(p.en || p.zhText))) continue
    for (const t of [p.en, p.zhText]) {
      if (!t) continue
      for (const line of t.split('\n')) { const x = noImg(line).trim(); if (x.length > 3 && !all.includes(x) && !(x.split(/ (?=\$\^\{\d{1,3}\}\$ )/).length > 1 && x.split(/ (?=\$\^\{\d{1,3}\}\$ )/).every((q) => all.includes(q.trim())))) { miss.push(`${p.from} ${p.t} ${x.slice(0, 60)}`); break } }
    }
  }
  return miss
}

if (import.meta.main) {
  const { work } = args('usage: node plan.mjs <key> [--work <dir>]')
  if (!has(work, 'divisions.json')) { console.error(`write ${work}/divisions.json first (see SKILL.md, step 2)`); process.exit(2) }
  const pairs = read(work, 'pairs.json')
  const ART = read(work, 'artifacts.json')
  const store = path.join(path.dirname(ARCHIVE_DB), 'artifacts')
  const sizeOf = Object.fromEntries(fs.readdirSync(store).filter((f) => !f.endsWith('.json')).map((f) => [f.split('.')[0], f]))
  const SIZE = Object.fromEntries(Object.entries(ART).filter(([, sha]) => sizeOf[sha]).map(([name, sha]) => [name, fs.statSync(path.join(store, sizeOf[sha])).size]))
  const ORN = new Set(Object.keys(SIZE).filter((name) => SIZE[name] < 2000))
  const nodes = buildPlan(pairs, read(work, 'divisions.json'), ART, ORN, SIZE)
  write(work, 'plan.json', nodes)
  const kinds = {}
  for (const n of nodes) kinds[n.kind] = (kinds[n.kind] || 0) + 1
  const left = unplaced(pairs, nodes)
  const imgs = pairs.filter((p) => p.t === 'img')
  const usedImgs = new Set(nodes.flatMap((n) => n.pairs))
  console.log(JSON.stringify({ nodes: nodes.length, ...kinds, joinedPageSplits: nodes.filter((n) => n.joined).length, figuresMissingImage: nodes.filter((n) => n.missingImg).length, imagesUsed: imgs.filter((p) => usedImgs.has(p.i)).length, images: imgs.length, ornaments: imgs.filter((p) => ORN.has(p.path.split('/').pop())).length, unplaced: left.length }))
  for (const p of left.slice(0, 20)) console.log('unplaced', p.from, p.t, clip(p.en || p.zhText, 60))
  const notesNoMark = nodes.filter((n) => n.kind === 'note' && !markRe(n.mark, !!n.bare).test(nodes.find((h) => h.id === n.parent).body)).length
  console.log(JSON.stringify({ notesWhoseHostShowsNoMark: notesNoMark }))
  const miss = notVerbatim(pairs, nodes)
  console.log(JSON.stringify({ sourceLinesNotVerbatim: miss.length }))
  for (const m of miss.slice(0, 20)) console.log('not verbatim', m)
}
