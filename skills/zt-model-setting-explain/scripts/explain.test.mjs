// node --test skills/zt-model-setting-explain/scripts/explain.test.mjs
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'
import { audit, displays, formatFaults, inSettingPart, inChapter, survey } from './explain.mjs'

const S = 'k/1|a'
const goodBody = (parent, tex) => [
  '本式说明一件事。',
  '',
  '**式子**',
  `$$${tex}$$`,
  `出处：[[${parent}]] 第 1 条。`,
  '',
  '**逐项读法**',
  '- $y$：产出。',
  '',
  '**经济含义**',
  '产出等于投入。',
  '',
  '**在模型中的作用**',
  '- 第 1 章用它求解，见 [[k/1|a|1]]。',
  '',
  '来源：[[k]] §2',
].join('\n')

function fixture() {
  const parts = {
    [S]: { facet: '设定', title: '设定：基本', body: '**设定**\n$$y = x \\tag {2.1}$$\n$$c_t = c_0\\gamma^t$$' },
    [`${S}|a`]: { facet: '符号表与读法', title: '符号表', body: '$$q=1$$' },
    [`${S}|b`]: { facet: '设定：需求', title: '设定：需求', body: '$$p = F\'(x)$$' },
    [`${S}|1`]: { facet: '第 1 章', title: '第 1 章', body: '' },
  }
  const tree = [
    { address: S, parent: 'k/1', edge: 'side', type: 'model', title: '设定：基本' },
    { address: `${S}|a`, parent: S, edge: 'side', type: 'model', title: '符号表' },
    { address: `${S}|b`, parent: S, edge: 'side', type: 'model', title: '设定：需求' },
    { address: `${S}|b|a`, parent: `${S}|b`, edge: 'side', type: 'idea', title: '解读 (2.4)：价格等于边际产出' },
    { address: `${S}|c`, parent: S, edge: 'side', type: 'idea', title: '解读 (2.1)：产出等于投入' },
    { address: `${S}|1`, parent: S, edge: 'direct', type: 'model', title: '第 1 章' },
  ]
  const texts = {
    [`${S}|b|a`]: { body: goodBody(`${S}|b`, "p = F'(x)"), kinds: { [`${S}|b`]: 'rests-on' } },
    [`${S}|c`]: { body: goodBody(S, 'y=x \\tag{2.1}'), kinds: {} },
  }
  return { S, parts, tree, texts }
}

const kinds = (r) => r.faults.map((f) => f.kind).sort()

test('a clean setting part has no fault and lists the unexplained equations as advice', () => {
  const r = audit(fixture())
  assert.deepEqual(r.faults, [])
  assert.deepEqual(r.explanations, [`${S}|b|a`, `${S}|c`])
  assert.deepEqual(r.uncovered.map((u) => u.card), [S]) // c_t = c_0 γ^t; the notation card is never listed
})

test('displays drops chart fences and reads the tag as the label', () => {
  const d = displays('x\n$$a = b \\tag {3.2}$$\n```chart\n$$not$$\n```\n$$c$$')
  assert.deepEqual(d.map((x) => x.label), ['(3.2)', null])
})

test('address helpers tell the setting part from the chapters', () => {
  assert.ok(inSettingPart(`${S}|b|a`, S))
  assert.ok(!inSettingPart(`${S}|1|a`, S))
  assert.ok(inChapter(`${S}|2|a`, S))
  assert.ok(!inChapter(`${S}|b`, S))
})

test('one: an explanation card shows exactly one display equation', () => {
  const f = fixture()
  f.texts[`${S}|c`].body = f.texts[`${S}|c`].body.replace('**逐项读法**', () => '$$z=1$$\n\n**逐项读法**') // a function: `$$` in a replacement string is one `$`
  assert.deepEqual(kinds(audit(f)), ['one'])
})

test('match: the display must be one of the parent display equations', () => {
  const f = fixture()
  f.texts[`${S}|c`].body = goodBody(S, 'y = 2x')
  assert.deepEqual(kinds(audit(f)), ['match'])
})

test('duplicate: two explanation cards of one parent on the same equation', () => {
  const f = fixture()
  f.tree.splice(5, 0, { address: `${S}|d`, parent: S, edge: 'side', type: 'idea', title: '解读 (2.1)：再说一次' })
  f.texts[`${S}|d`] = { body: goodBody(S, 'y = x \\tag {2.1}'), kinds: {} }
  assert.deepEqual(kinds(audit(f)), ['duplicate'])
})

test('order: an explanation card filed before a setting of the same parent', () => {
  const f = fixture()
  const [c] = f.tree.splice(4, 1)
  f.tree.splice(1, 0, c) // S|c now before S|a and S|b in filing order
  assert.deepEqual(kinds(audit(f)), ['order'])
})

test('place: under the notation card, as a Direct successor, or with successors', () => {
  const f = fixture()
  f.tree[4] = { ...f.tree[4], parent: `${S}|a` }
  f.texts[`${S}|c`].body = goodBody(`${S}|a`, 'q=1')
  assert.ok(kinds(audit(f)).includes('place'))
  const g = fixture()
  g.tree[3] = { ...g.tree[3], edge: 'direct' }
  assert.deepEqual(kinds(audit(g)), ['place'])
  const h = fixture()
  h.tree.push({ address: `${S}|c|a`, parent: `${S}|c`, edge: 'side', type: 'idea', title: '解读 (2.1)：子卡' })
  h.texts[`${S}|c|a`] = { body: goodBody(`${S}|c`, 'y=x'), kinds: {} }
  assert.ok(kinds(audit(h)).filter((k) => k === 'place').length >= 2)
})

test('kind: rests-on to a chapter or a later card, relaxes to anything', () => {
  const f = fixture()
  f.texts[`${S}|b|a`].kinds = { [`${S}|1`]: 'rests-on', [`${S}|c`]: 'rests-on', [S]: 'relaxes' }
  assert.deepEqual(kinds(audit(f)), ['kind', 'kind', 'kind'])
  const g = fixture()
  g.texts[`${S}|c`].kinds = { [`${S}|b|a`]: 'rests-on', [`${S}|b`]: 'contrasts' } // an earlier explanation: a premise
  assert.deepEqual(kinds(audit(g)), [])
})

test('type, stray and title faults', () => {
  const f = fixture()
  f.tree.push({ address: `${S}|e`, parent: S, edge: 'side', type: 'hub', title: 'x' })
  f.tree.push({ address: `${S}|f`, parent: S, edge: 'side', type: 'idea', title: '备注：杂项' })
  f.tree[4] = { ...f.tree[4], title: '解读 (2.1) 没有冒号' }
  assert.deepEqual(kinds(audit(f)), ['stray', 'title', 'type'])
})

test('format: the fixed skeleton of the body', () => {
  assert.deepEqual(formatFaults(goodBody('P', 'y=x'), 'P'), [])
  const noLead = goodBody('P', 'y=x').replace('本式说明一件事。\n', '')
  assert.deepEqual(formatFaults(noLead, 'P'), ['no lead paragraph before **式子**'])
  const noSource = goodBody('P', 'y=x').replace('出处：[[P]] 第 1 条。', '')
  assert.match(formatFaults(noSource, 'P')[0], /出处/)
  const noWhy = goodBody('P', 'y=x').replace('**经济含义**', '**其他**')
  assert.match(formatFaults(noWhy, 'P').join(), /怎样得出/)
  const lastWrong = goodBody('P', 'y=x').replace('**在模型中的作用**', '**作用**')
  assert.match(formatFaults(lastWrong, 'P').join(), /在模型中的作用/)
  const noRef = goodBody('P', 'y=x').replace('来源：[[k]] §2', '')
  assert.match(formatFaults(noRef, 'P').join(), /来源/)
  const derived = goodBody('P', 'y=x').replace('**经济含义**', '**怎样得出**')
  assert.deepEqual(formatFaults(derived, 'P'), [])
})

test('survey lists each setting-part card with its equations and their explanation cards', () => {
  const rows = survey(fixture())
  assert.deepEqual(rows.map((r) => r.card), [S, `${S}|a`, `${S}|b`])
  assert.equal(rows[0].equations[0].covered_by, `${S}|c`)
  assert.equal(rows[0].equations[1].covered_by, null)
  assert.ok(rows[1].notation)
})

test('the CLI prints its usage and exits 2 with no arguments', () => {
  const r = spawnSync(process.execPath, [fileURLToPath(new URL('./explain.mjs', import.meta.url))], { encoding: 'utf8' })
  assert.equal(r.status, 2)
  assert.match(r.stderr, /usage: node explain\.mjs survey/)
})
