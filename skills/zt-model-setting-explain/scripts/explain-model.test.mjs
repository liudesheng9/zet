// node --test explain-model.test.mjs
import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { cardFaults, coverage, headOf, isExplanation, linksOf, readDrafts } from './explain-model.mjs'

const tail = '\n\n来源：本卡是 Claude 的解读，原文见 [[k2000x]] 第 2 节。'
const equation = { address: 'k2000x/1|a|1|a', isHead: false, body: '$$x<1$$' }
const spoken = { address: 'k2000x/1|a|b', isHead: false, body: '一条没有式子的假设。' }
const head = { address: 'k2000x/1', isHead: true, body: '' }
const reading = (first, at) => `导言。\n\n**${first}**\n${first === '式子' ? '$$x < 1$$\n' : '一句陈述。'}出处：[[${at}]] 的陈述。\n\n**逐项读法**\n- $x$：数量。\n\n**经济含义**\n含义。\n\n**在模型中的作用**\n- 作用。${tail}`
const intuition = ['核心机制', '推理链条', '一个例子', '结论靠什么成立', '怎样读这个模型'].map((s) => `**${s}**\n内容。`).join('\n\n')

test('an equation card that follows the format has no fault', () => {
  assert.deepEqual(cardFaults({ title: '解读门槛：上下限', body: reading('式子', equation.address), parent: equation }), [])
})

test('a statement card opens with 陈述 when the parent states no display equation', () => {
  assert.deepEqual(cardFaults({ title: '解读假设 2：代价不同', body: reading('陈述', spoken.address), parent: spoken }), [])
  assert.ok(cardFaults({ title: '解读假设 2：代价不同', body: reading('式子', spoken.address), parent: spoken }).length)
})

test('a changed equation and a missing provenance line are faults', () => {
  const body = reading('式子', equation.address).replace('x < 1', 'x < 2').replace('本卡是 Claude 的解读，', '')
  const faults = cardFaults({ title: '解读门槛：上下限', body, parent: equation }).join('\n')
  assert.match(faults, /verbatim/)
  assert.match(faults, /last line/)
})

test('a 直觉 card has its five sections in order and no display equation', () => {
  const ok = { title: '直觉：一句话', body: `导言。\n\n${intuition}${tail}`, parent: head }
  assert.deepEqual(cardFaults(ok), [])
  assert.deepEqual(cardFaults({ ...ok, body: ok.body.replace('推理链条', '识别思路') }), [])
  assert.ok(cardFaults({ ...ok, body: ok.body.replace('**一个例子**\n内容。\n\n', '') }).length)
  assert.ok(cardFaults({ ...ok, body: ok.body.replace('内容。', () => '$$x$$') }).some((f) => /no display/.test(f)))
})

test('a term link in a heading reads as its label', () => {
  const linked = intuition.replace('**核心机制**', '**核心[[机制@k2000x/9|a]]**').replace('**推理链条**', '**[[识别@k2000x/9|b]]思路**')
  assert.deepEqual(cardFaults({ title: '直觉：一句话', body: `导言。\n\n${linked}${tail}`, parent: head }), [])
})

test('coverage: a formal model needs its 直觉, results and stated equations', () => {
  const parts = [['1|a', '设定', '$$y=x$$'], ['1|a|b', '假设 1', '话。'], ['1|a|1|a', '结果：甲', '$$x<1$$'], ['1|a|1|a|a', '推导：甲', '$$x<1$$']]
    .map(([a, facet, body]) => ({ address: `k2000x/${a}`, facet, body }))
  const model = { address: 'k2000x/1', level: 'formal', parts }
  const none = coverage(model, new Map())
  assert.deepEqual(none.required.map((r) => r.address), ['k2000x/1', 'k2000x/1|a', 'k2000x/1|a|1|a'])
  assert.deepEqual(none.advice.map((r) => r.address), ['k2000x/1|a|b'])
  const all = new Map(none.required.map((r) => [r.address, [{}]]))
  assert.deepEqual(coverage(model, all).required, [])
})

test('coverage: an empirical model needs a baseline, an assumption and an estimate per chapter', () => {
  const parts = [['1|a|2|a', '假设 1'], ['1|a|3', '规格：基准'], ['1|a|3|a', '规格：加控制'], ['1|a|4', '第 1 章：估计'], ['1|a|4|a', '表 2']]
    .map(([a, facet]) => ({ address: `k2000x/${a}`, facet, body: '' }))
  const model = { address: 'k2000x/1', level: 'empirical', parts }
  assert.deepEqual(coverage(model, new Map()).required.map((r) => r.address), ['k2000x/1', 'k2000x/1|a|3', 'k2000x/1|a|2|a', 'k2000x/1|a|4'])
  assert.deepEqual(coverage(model, new Map([['k2000x/1|a|4|a', [{}]]])).required.map((r) => r.address), ['k2000x/1', 'k2000x/1|a|3', 'k2000x/1|a|2|a'])
})

test('drafts read in file order; a malformed draft is named', () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'zt-explain-'))
  fs.writeFileSync(path.join(dir, '02-b.md'), 'no header')
  fs.writeFileSync(path.join(dir, '01-a.md'), 'parent: k2000x/1|a\r\n\r\n# 解读甲：乙\r\n\r\n正文\r\n')
  const [a, b] = readDrafts(dir)
  assert.deepEqual(a, { id: '01-a', parent: 'k2000x/1|a', title: '解读甲：乙', body: '正文' })
  assert.ok(b.error)
  fs.rmSync(dir, { recursive: true })
})

test('only Claude card titles count as explanations', () => {
  assert.ok(isExplanation('直觉：甲') && isExplanation('解读 (3)：甲'))
  assert.ok(!isExplanation('直觉上如此') && !isExplanation('结果：甲'))
})

test('a part belongs to the innermost Model Card above it', () => {
  const heads = ['k2000x/1', 'k2000x/1|a|2|b', 'k2000x/10']
  assert.equal(headOf('k2000x/1|a|2|b|a', heads), 'k2000x/1|a|2|b')
  assert.equal(headOf('k2000x/1|a|2', heads), 'k2000x/1')
  assert.equal(headOf('k2000x/10|a', heads), 'k2000x/10')
  assert.equal(headOf('k2000x/2', heads), null)
})

test('a Link to an earlier draft keeps its @; a Term link gives its address', () => {
  assert.deepEqual(linksOf('见 [[@001-model]]、[[k2000x/1|a]] 与 [[弹性@k2000x/9|b]]'), [
    { label: undefined, target: '@001-model' }, { label: undefined, target: 'k2000x/1|a' }, { label: '弹性', target: 'k2000x/9|b' }])
})
