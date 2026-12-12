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
