// Step 1. Find the book's Chinese bilingual Markdown and survey it.
// usage: node source.mjs <key> [--work <dir>]
// Writes <work>/config.json and <work>/headings.txt, and a draft <work>/divisions.draft.json that the
// agent corrects into <work>/divisions.json (the one judgement of this skill; see SKILL.md).
import fs from 'node:fs'
import { args, connect, file, has, write, isZh, plain, clip } from './lib.mjs'

const { key, work } = args('usage: node source.mjs <key> [--work <dir>]')
const z = await connect()
const root = await z.call('get_card', { at: key })
if (root.error) { console.error('no Literature root', key, JSON.stringify(root.error)); process.exit(1) }
const ids = [...new Set([...root.value.body.matchAll(/\(scholar:(\d+)\)/g)].map((m) => +m[1]))]
const files = []
for (const id of ids) {
  const r = await z.call('scholar_archive_file', { file_id: id })
  if (r.value?.path) files.push({ id, name: r.value.name, path: r.value.path, relative_path: r.value.relative_path })
}
z.close()
const bilingual = files.find((f) => /zh-bilingual\.md$/i.test(f.name))
const pdf = files.find((f) => /\.pdf$/i.test(f.name))
if (!bilingual) {
  console.error('the root names no *.zh-bilingual.md document; files:', files.map((f) => `${f.id} ${f.name}`).join(', '))
  process.exit(1)
}
const config = {
  key,
  sourceId: bilingual.id,
  sourcePath: bilingual.path,
  archiveDir: bilingual.relative_path.split('/').slice(0, -1).join('/'),
  pdfId: pdf?.id ?? null,
  rootTitle: root.value.title,
}
write(work, 'config.json', config)

// Headings with their line numbers, English and Chinese side by side, for the division list.
const lines = fs.readFileSync(config.sourcePath, 'utf8').split(/\r?\n/)
const heads = []
lines.forEach((l, i) => { const m = l.match(/^(#{1,6})\s+(.*)$/); if (m) heads.push({ line: i + 1, level: m[1].length, text: m[2].trim(), zh: isZh(m[2]) }) })
const out = heads.map((h) => `${String(h.line).padStart(6)}  ${'#'.repeat(h.level)} ${clip(plain(h.text), 90)}`)
fs.writeFileSync(file(work, 'headings.txt'), out.join('\n') + '\n')

// Draft: a chapter at each English heading that opens on a chapter word or number, else nothing.
const chap = /^(chapter\s+\d+|\d{1,2}\s*$|\d{1,2}[.:]\s|part\s+[ivx\d]+|appendix|index|plates?\b|bibliography|references)/i
const marks = heads.filter((h) => !h.zh && chap.test(plain(h.text)))
const divisions = [{ key: 'front', kind: 'front', from: 1, to: (marks[0]?.line ?? lines.length + 1) - 1, label: '前', title: '卷首', main: null }]
let n = 0
marks.forEach((h, i) => {
  const to = (marks[i + 1]?.line ?? lines.length + 1) - 1
  const t = plain(h.text)
  if (/^part\s/i.test(t)) divisions.push({ key: `part${divisions.length}`, kind: 'part', from: h.line, to, label: t, en: t, zh: '', main: null })
  else if (/^index/i.test(t)) divisions.push({ key: `ix${divisions.length}`, kind: 'index', from: h.line, to, label: '索引', main: null })
  else if (/^plates?\b/i.test(t)) divisions.push({ key: 'plates', kind: 'plates', from: h.line, to, label: '图版', main: null })
  else if (/^(appendix|bibliography|references)/i.test(t)) divisions.push({ key: `back${divisions.length}`, kind: 'back', from: h.line, to, label: t, main: null })
  else divisions.push({ key: `c${++n}`, kind: 'chapter', n, from: h.line, to, main: null })
})
write(work, 'divisions.draft.json', { title: { en: '', zh: '' }, titlePageEnd: 0, divisions })

// The Literature tree's top line, to fill each division's `main`.
const top = []
let at = root.value.direct?.address
const z2 = await connect()
while (at) {
  const c = await z2.call('get_card', { at })
  if (c.error) break
  top.push(`${at}  [${c.value.type}] ${clip(c.value.title, 70)}`)
  at = c.value.direct?.address
}
z2.close()
fs.writeFileSync(file(work, 'top-line.txt'), top.join('\n') + '\n')
console.log(JSON.stringify({ ...config, headings: heads.length, draftDivisions: divisions.length, topLine: top.length, divisionsReady: has(work, 'divisions.json') }, null, 1))
console.log(`next: read ${file(work, 'headings.txt')} and ${file(work, 'top-line.txt')}, then write ${file(work, 'divisions.json')}`)
