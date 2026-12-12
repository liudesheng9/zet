// node --test plan.test.mjs
import test from 'node:test'
import assert from 'node:assert/strict'
import { parseSource } from './parse.mjs'
import { buildPlan, unplaced } from './plan.mjs'

// Two pages of one chapter: a page-split paragraph, page-local note marks, a cited figure, a table.
const source = [
  '# Chapter One Title', '', '# 第一章标题', '',
  'The city grew along the canal$^{1}$ and its', '', '城市沿运河发展$^{1}$，并且', '',
  'markets spread east (Fig. 1.1).', '', '市场向东扩展（图 1.1）。', '',
  '$^{1}$ See the survey of 1898.', '', '$^{1}$ 见 1898 年的调查。', '',
  '![](images/a.jpg)', '', 'Figure 1.1 The canal.', '', '图 1.1 运河。', '',
  'A second page opens here with a new note$^{1}$.', '', '第二页从这里开始，有一条新的注$^{1}$。', '',
  'Table 1.1 Prices', '', '表 1.1 价格', '',
  '<table><tr><td>wheat</td><td>8</td></tr></table>', '',
  '$^{1}$ A different first note.', '', '$^{1}$ 另一条第一注。', '',
].join('\n')

const spec = { title: { en: 'A BOOK', zh: '一本书' }, titlePageEnd: 0, divisions: [{ key: 'c1', kind: 'chapter', n: 1, from: 1, to: 1e9 }] }
const pairs = parseSource(source)
const nodes = buildPlan(pairs, spec, { 'a.jpg': 'f'.repeat(64) })
const by = Object.fromEntries(nodes.map((n) => [n.id, n]))
const kind = (k) => nodes.filter((n) => n.kind === k)

test('the chapter Card carries both titles and roots the plan', () => {
  const [c] = kind('chapter')
  assert.equal(c.parent, 'ROOT')
  assert.equal(c.title, '第 1 章 第一章标题')
  assert.match(c.body, /\*\*Chapter One Title\*\*/)
})

test('a paragraph cut by a page is one Card, English then Chinese', () => {
  const p = kind('p')[0]
  assert.match(p.body, /canal\$\^\{1\}\$ and its markets spread east/)
  assert.ok(p.body.indexOf('The city') < p.body.indexOf('城市'))
  assert.equal(p.joined, 1)
  assert.equal(p.title.startsWith('1·1 '), true)
})

test('each note hangs on the paragraph of its own page, even when marks repeat', () => {
  const [first, second] = kind('note')
  const [p1, p2] = kind('p')
  assert.equal(first.parent, p1.id)
  assert.match(first.body, /1898/)
  assert.equal(second.parent, p2.id)
  assert.match(second.body, /different first note/)
  assert.equal(first.edge, 'side')
})

test('a figure hangs on the paragraph that cites it, with image and both captions', () => {
  const [f] = kind('figure')
  assert.equal(by[f.parent].kind, 'p')
  assert.match(by[f.parent].body, /Fig\. 1\.1/)
  assert.match(f.body, /artifact:f{64}/)
  assert.match(f.body, /Figure 1\.1 The canal\.[\s\S]*图 1\.1 运河。/)
})

test('a table stays whole in the chain with its caption', () => {
  const [t] = kind('table')
  assert.equal(t.edge, 'direct')
  assert.match(t.body, /Table 1\.1 Prices[\s\S]*表 1\.1 价格[\s\S]*<table>/)
})

test('every source block is placed', () => {
  assert.deepEqual(unplaced(pairs, nodes), [])
})

test('[[ in copied text is stored as entities so it is no Link', () => {
  const plan = buildPlan(parseSource('# T\n\n# 题\n\nSee [[restored]] text here.\n\n见 [[补]] 文字。\n'), spec, {})
  const p = plan.find((n) => n.kind === 'p')
  assert.ok(!p.body.includes('[['))
  assert.match(p.body, /\[&#91;restored\]&#93;/)
})

test('a "Chapter I" number heading opens the title block; the title after it names the chapter', () => {
  const src = '# Chapter I\n\n# 第一章\n\n# Land\n\n# 土地\n\n# Oils\n\n# 油\n\nOlive oil was rare.\n\n橄榄油很少。\n'
  const plan = buildPlan(parseSource(src), spec, {})
  const c = plan.find((n) => n.kind === 'chapter')
  assert.equal(c.title, '第 1 章 土地')
  assert.match(c.body, /^\*\*Chapter I\*\*\n\n\*\*第一章\*\*/)
  const s = plan.filter((n) => n.kind === 'section')
  assert.deepEqual(s.map((x) => x.title), ['油'])
  assert.match(s[0].body, /\*\*Oils\*\*[\s\S]*\*\*油\*\*/)
})

test('a numbered line after an image is its caption; a glyph image inside a line stays in the text', () => {
  const src = '# T\n\n# 题\n\n![](images/g.jpeg)*t3-š*—Lake Land\n\n![](images/g.jpeg)*t3-š*——湖地\n\nThe city lies by the lake.\n\n城市在湖边。\n\n![](images/31.jpeg)\n\n2. Google Earth image of Lahun area.\n\n2. 拉洪地区的 Google Earth 影像。\n'
  const plan = buildPlan(parseSource(src), spec, { 'g.jpeg': 'a'.repeat(64), '31.jpeg': 'b'.repeat(64) })
  const glyph = plan.find((n) => n.kind === 'list' || (n.kind === 'p' && /Lake Land/.test(n.body)))
  assert.match(glyph.body, /!\[\]\(artifact:a{64}\)\*t3-š\*—Lake Land/)
  assert.ok(!glyph.title.includes('!['))
  const [f] = plan.filter((n) => n.kind === 'figure')
  assert.match(f.body, /artifact:b{64}[\s\S]*2\. Google Earth[\s\S]*拉洪/)
  assert.equal(f.edge, 'side')
})

test('an inset takes its lines out of the chapter around it; endnotes hang on the paragraph with their mark', () => {
  const src = ['# Chapter 1. Lake', '', '# 第 1 章　湖', '', 'First line$^{1}$ here.', '', '第一行$^{1}$。', '',
    '## Color Plates', '', '## 彩色图版', '', '![](images/p.jpeg)', '', '1. A plate.', '', '1. 一张图版。', '',
    'Second line$^{2}$ here.', '', '第二行$^{2}$。', '',
    '# Notes', '', '# 注释', '', '## Chapter 1', '', '## 第1章', '',
    '$^{1}$ Note one.', '', '$^{2}$ Note two.', '', '$^{1}$ 注一。', '', '$^{2}$ 注二。', ''].join('\n')
  const lines = src.split('\n')
  const at = (s) => lines.indexOf(s) + 1
  const spec2 = { title: { en: 'B', zh: '书' }, titlePageEnd: 0, divisions: [
    { key: 'c1', kind: 'chapter', n: 1, from: 1, to: at('# Notes') - 1 },
    { key: 'plates', kind: 'plates', inset: true, from: at('## Color Plates'), to: at('Second line$^{2}$ here.') - 1, label: '图版' },
    { key: 'notes', kind: 'notes', from: at('# Notes'), to: 1e9, label: '注释', sections: { 'Chapter 1': 'c1' } }] }
  const ps = parseSource(src)
  const plan = buildPlan(ps, spec2, { 'p.jpeg': 'c'.repeat(64) })
  const c = plan.find((n) => n.kind === 'chapter')
  assert.equal(c.title, '第 1 章 湖')
  const paras = plan.filter((n) => n.kind === 'p')
  assert.equal(paras.length, 2)
  assert.equal(paras[1].parent, paras[0].id) // the plates do not cut the chapter's chain
  const notes = plan.filter((n) => n.kind === 'note')
  assert.deepEqual(notes.map((n) => plan.find((h) => h.id === n.parent).id), [paras[0].id, paras[1].id])
  const fig = plan.find((n) => n.kind === 'figure')
  const plates = plan.find((h) => h.id === fig.parent)
  assert.equal(plates.title, '图版 彩色图版')
  assert.equal(plates.parent, c.id) // on the top line right after the chapter that binds it
  assert.deepEqual(unplaced(ps, plan), [])
})
