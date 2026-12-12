// Step 5. Create the attached subtree <key>~k and write the plan into it, in order; then set the
// subtree root's text and the Literature root's pointer line. Resumable: state.json maps node id
// to {handle, pid, coord}, subtree.json holds the subtree; op_keys make a repeated call safe.
// usage: node write.mjs <key> [--work <dir>] [--limit N] [--opv N]
// --opv N: a rebuild after the subtree was deleted; versions the op_keys, which would otherwise replay the deleted Cards
import { args, connect, read, write, has, zhNum } from './lib.mjs'

const { key, work } = args('usage: node write.mjs <key> [--work <dir>] [--limit N]')
const argv = process.argv.slice(2)
const limit = argv.includes('--limit') ? +argv[argv.indexOf('--limit') + 1] : Infinity
const opv = argv.includes('--opv') ? `v${+argv[argv.indexOf('--opv') + 1]}` : 'v1'
const config = read(work, 'config.json')
const spec = read(work, 'divisions.json')
const nodes = read(work, 'plan.json')
const state = has(work, 'state.json') ? read(work, 'state.json') : {}
const z = await connect()

// ---------- the subtree ----------
let sub = has(work, 'subtree.json') ? read(work, 'subtree.json') : null
if (!sub) {
  const listed = await z.call('list_connection_trees', { attached_to: key })
  const trees = listed.value?.trees || listed.value?.connection_trees || []
  const old = trees.find((t) => t.purpose === '原文')
  if (old) { console.error(`${key} already has an original-text subtree ${old.tree}; put {"tree", "root_placement_id"} into ${work}/subtree.json to resume it`); process.exit(1) }
  const title = `原文（中英对照）：${spec.title.en || config.rootTitle}`
  const r = await z.call('create_connection_tree', { title, attached_to: key, purpose: '原文', op_key: `orig-${key}-tree-${opv}` })
  if (r.error) { console.error('create_connection_tree', JSON.stringify(r.error)); process.exit(1) }
  sub = { tree: r.value.tree, tree_id: r.value.tree_id, root_placement_id: r.value.root_placement_id }
  write(work, 'subtree.json', sub)
}

// ---------- the Cards ----------
let done = 0, warned = 0
const t0 = Date.now()
for (const n of nodes) {
  if (state[n.id]) continue
  if (done >= limit) break
  const parentPid = n.parent === 'ROOT' ? sub.root_placement_id : state[n.parent]?.pid
  if (!parentPid) { console.error('no parent for', n.id, n.parent); break }
  const r = await z.call('create_connection_card', { tree: sub.tree, parent_placement_id: parentPid, edge: n.edge, title: n.title, body: n.body, type: 'idea', op_key: `orig-${key}-${n.id}-${opv}` })
  if (r.error) { console.error('ERROR', n.id, n.title, JSON.stringify(r.error).slice(0, 600)); break }
  const v = r.value
  state[n.id] = { handle: v.address || v.handle, pid: v.placement_id || v.coord_id, coord: v.coord }
  if (v.warnings?.length) warned++
  done++
  if (done % 50 === 0) { write(work, 'state.json', state); console.log(new Date().toISOString(), 'written', Object.keys(state).length, '/', nodes.length, ((Date.now() - t0) / done).toFixed(0), 'ms/Card') }
}
write(work, 'state.json', state)
const complete = nodes.every((n) => state[n.id])
console.log(JSON.stringify({ subtree: sub.tree, writtenNow: done, withWarnings: warned, total: Object.keys(state).length, of: nodes.length, complete }))

// ---------- the two root texts ----------
if (complete) {
  const hasParts = spec.divisions.some((d) => d.kind === 'part')
  const name = (d) => ({ front: '卷首', part: d.label, chapter: '各章', index: '索引', plates: '图版' })[d.kind] ?? d.label
  const line = []
  for (const d of spec.divisions) {
    if ((d.kind === 'chapter' && hasParts) || d.inset) continue
    const t = name(d)
    if (line.at(-1)?.t === t) line.at(-1).n++; else line.push({ t, n: 1 })
  }
  const topLine = line.map(({ t, n }) => (t === '索引' && n > 1 ? `${zhNum(n)}种索引` : t)).join('、')
  const hasIndex = spec.divisions.some((d) => d.kind === 'index')
  const rootBody = [
    '本子树是原书的抄本，不是对原书的理解或摘要。每张卡抄录原书的一段英文原文和它的中文译文。文字取自中英对照 Markdown，没有改写。',
    ['排列方式：',
      `- 主线按原书顺序排列：${topLine}。`,
      hasParts && '- 每一部分的各章是这一部分的 Side 分支。',
      ...spec.divisions.filter((d) => d.inset).map((d) => {
        const host = spec.divisions.find((x) => x !== d && !x.inset && x.from <= d.from && x.to >= d.to)
        const where = host?.kind === 'chapter' ? `第 ${host.n} 章` : host?.label || '前一部分'
        return `- ${d.label}在原书中插在${where}的正文之间。它在主线上排在${where}之后，${where}的正文不因它中断。`
      }),
      '- 每章先列开篇段落，再列各小节。每个小节的段落按原文顺序组成 Direct 链。',
      '- 一段原文的脚注挂在这张段落卡的 Side 分支上。段落提到的插图也挂在这里。',
      spec.divisions.some((d) => d.kind === 'notes') && '- 原书的尾注同样挂在载有其注码的段落卡下。注释部分只保留各章的小标题，找不到注码的尾注留在原处。',
      '- 表格整张保留在原位。表注挂在表格卡的 Side 分支上。',
      `- 跨页断开的段落已接回一张卡。${hasIndex ? '索引条目按原顺序每 40 条一组。' : ''}`,
    ].filter(Boolean).join('\n'),
    `文献树里依据原文写成的卡，以它所依据的原文卡为 Side 后继。同一张原文卡可以有多个坐标：它在文献树里的每个坐标，都挂在一张依据它写成的卡下。`,
    `原书文档：[中英对照 Markdown](scholar:${config.sourceId})${config.pdfId ? ` · [原书 PDF](scholar:${config.pdfId})` : ''}`,
  ].join('\n\n')
  const s = await z.call('get_card', { at: sub.tree })
  if (s.value && s.value.body.trim() !== rootBody.trim()) {
    const e = await z.call('edit_card', { at: sub.tree, body: rootBody, base: s.value.text })
    console.log('subtree root', e.error ? JSON.stringify(e.error).slice(0, 300) : 'set')
  }
  const pointer = `原书的中英对照原文见子树 [[${sub.tree}]]：一段原文一张卡，按原书顺序排列。`
  const m = await z.call('get_card', { at: key })
  if (m.value && !m.value.body.includes(`[[${sub.tree}]]`)) {
    const body = m.value.body.includes('原书文档：') ? m.value.body.replace('原书文档：', `${pointer}\n\n原书文档：`) : `${m.value.body.trimEnd()}\n\n${pointer}`
    const e = await z.call('edit_card', { at: key, body, base: m.value.text })
    console.log('Literature root pointer', e.error ? JSON.stringify(e.error).slice(0, 300) : 'added')
  }
}
z.close()
