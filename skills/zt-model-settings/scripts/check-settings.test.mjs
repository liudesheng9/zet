// node --test check-settings.test.mjs
import test from 'node:test'
import assert from 'node:assert/strict'
import { audit, notationSymbols, baseSymbols } from './check-settings.mjs'

const S = 'K/4|a|a'
const row = (address, facet, title, line = 'side') => ({ address, facet, title, line })
const order = [
  row(S, '设定', '设定：参与者与时点', 'main'),
  row(S + '|a', '符号表与读法', '符号表：全模型的符号'),
  row(S + '|b', '设定：信息', '设定：两类信息不对称'),
  row(S + '|c', '推导：管理跨度项', '推导：管理跨度项'),
  row(S + '|1', '第 1 章：直觉', '第 1 章：分工减少错配', 'main'),
  row(S + '|1|a', '设定', '设定：异质工厂与工人'),
  row(S + '|2', '第 2 章：生产', '第 2 章：生产技术', 'main'),
  row(S + '|2|a', '结果：效率', '结果：专业化提高效率'),
  row(S + '|2|a|a', '任务配置', '设定：任务配置与任务范围 (2)'),
  row(S + '|2|a|a|1', '推导：效率 (4)', '推导：由错配得到效率 (4)'),
  row(S + '|3', '第 3 章：第二阶段', '第 3 章：第二阶段', 'main'),
  row(S + '|3|a', '本阶段的设定', '设定：第二阶段只选职业数量'),
  row(S + '|3|a|1', '利润 (11)', '利润：收入减成本'),
  row(S + '|3|b', '结果：最优性', '结果：利润单峰'),
]
const body = {
  [S + '|a']: '| 符号 | 含义 |\n|---|---|\n| $\\lambda$ | 工人效率 |\n| $H$ | 辅助量 |',
  [S + '|2|a|a|1']: '**步骤**\n1. 记 $H=\\eta+\\pi x$，对 $H$ 求导。\n2. 记 $Q(\\omega)=C-\\gamma H$。',
  [S + '|3|b']: '**本章设定**\n- 工厂已知第三阶段的解。\n\n**结果**\n利润单峰。\n- 假设 $\\gamma>\\sigma-1$，它保证单峰。\n- 由于假设 $\\gamma>\\sigma-1$，指数为正。',
}
const cards = new Map(order.map((r) => [r.address, { ...r, body: body[r.address] || '' }]))

test('every setting, assumption and notation lives in the setting part; nothing else does', () => {
  const r = audit({ build: { setting: S, order } }, cards)
  assert.deepEqual(r.outside.map((f) => f.card), [S + '|1|a', S + '|2|a|a', S + '|3|a'])
  // A setting's own derivation does not go with it: the derivation stays in its chapter.
  assert.deepEqual(r.outside.find((f) => f.card === S + '|3|a').leave, [S + '|3|a|1'])
  assert.deepEqual(r.inside.map((f) => f.card), [S + '|c'])
  assert.equal(r.ok, false)
})

test('an assumption stated in a chapter card is a fault; a use of one is advice; local notation must be in the notation card', () => {
  const r = audit({ build: { setting: S, order } }, cards)
  assert.deepEqual(r.stated.map((f) => [f.card, f.what]), [[S + '|3|b', '**本章设定**'], [S + '|3|b', '假设 $\\gamma>\\sigma-1$，它保证单峰。']])
  assert.deepEqual(r.uses.map((f) => f.card), [S + '|3|b'])
  // H is in the notation card; Q(ω) is not.
  assert.deepEqual(r.notation.map((f) => [f.card, f.symbol]), [[S + '|2|a|a|1', 'Q(\\omega)']])
})

test('a definition written with := names the symbol before it, without the colon', () => {
  const defs = new Map(cards)
  defs.set(S + '|2|a|a|1', { ...cards.get(S + '|2|a|a|1'), body: '**步骤**\n1. 记 $H:=\\eta+\\pi x$，对 $H$ 求导。\n2. 记 $Q(\\omega):=C-\\gamma H$。' })
  const r = audit({ build: { setting: S, order } }, defs)
  assert.deepEqual(r.notation.map((f) => [f.card, f.symbol]), [[S + '|2|a|a|1', 'Q(\\omega)']])
})

const start = (deps) => '**起点**\n' + (deps.length ? deps.map((d) => `- 依赖 [[${d}]] 的设定。`).join('\n') : '- 原始设定：不依赖其他设定。') + '\n\n**设定**\n1. x'
const tree = (rows) => {
  const order = rows.map(([address, facet, parent, deps, body = '']) => ({ address, facet, title: facet, line: parent ? 'side' : 'main' }))
  const cards = new Map(rows.map(([address, facet, , deps, body = '']) => [address, { facet, title: facet, body: deps === null ? body : start(deps) + body }]))
  const parents = new Map(rows.map(([address, , parent]) => [address, parent]))
  const relations = rows.flatMap(([from, , , deps]) => (deps || []).map((to) => ({ from, to, kind: 'rests-on' })))
  return { m: { build: { setting: S, order }, relations }, cards, parents }
}

test('a setting part reads as a dependency tree: each setting declares its start, rests on its parent, and on nothing later', () => {
  const { m, cards, parents } = tree([
    [S, '设定', null, []],
    [S + '|a', '符号表与读法', S, null, '| 符号 | 含义 |\n| $L$ | 工人数 |\n| $b(\\omega)$ | 任务范围 |'],
    [S + '|b', '设定：任务配置 (2)', S, [S], '\n任务范围 $b(\\omega)$，$L$ 个工人。'],
    [S + '|b|1', '设定：信息', S + '|b', [S + '|b']],
    [S + '|b|2', '设定：加总', S + '|b|1', [S + '|b']],          // filed after the information, rests only on b
    [S + '|c', '设定：时序', S, [S + '|d']],                      // rests on a later setting
    [S + '|d', '设定：开放经济', S, null, '**内容**\n1. 两国。'],   // no start section
    [S + '|1', '第 1 章：直觉', S, [S]],
  ])
  const r = audit(m, cards, parents)
  assert.deepEqual(r.start.map((f) => f.card), [S + '|d'])
  assert.deepEqual(r.misfiled.map((f) => [f.card, f.parent]), [[S + '|b|2', S + '|b|1']])
  assert.deepEqual(r.order.map((f) => [f.card, f.premise]), [[S + '|c', S + '|d']])
  // The reading aid: the notation symbols each setting uses first, in reading order.
  assert.deepEqual(r.introduces.find((x) => x.card === S + '|b').symbols, ['L', 'b(\\omega)'])
  assert.equal(r.ok, false)
})

test('notation symbols: split outside brackets, TeX spaces dropped, cut at = and \\in', () => {
  assert.deepEqual(notationSymbols('| 符号 | 含义 |\n| --- | --- |\n| $L,\\ Z=(Z_1,\\dots,Z_N)$ | 要素 |\n| $\\lambda(i,\\omega)$、$\\theta\\in\\Theta$ | x |'), ['L', 'Z', '\\lambda(i,\\omega)', '\\theta'])
})

test('a clean model passes', () => {
  const keep = order.filter((o) => [S, S + '|a', S + '|b', S + '|1', S + '|2', S + '|2|a'].includes(o.address))
  // The notation card lists only symbols the model uses.
  const clean = new Map([...cards].map(([a, c]) => [a, isSettingRow(c) ? { ...c, body: start(a === S ? [] : [S]) } : a === S + '|a' ? { ...c, body: '' } : c]))
  const r = audit({ build: { setting: S, order: keep }, relations: [{ from: S + '|b', to: S, kind: 'rests-on' }] }, clean, new Map(keep.map((o) => [o.address, o.address === S ? null : S])))
  assert.equal(r.ok, true, JSON.stringify(r))
})

function isSettingRow(c) { return /^设定/.test(c.facet) || /^设定/.test(c.title) }

test('a setting shared from another model is not filed outside: its home model checks where it is filed', () => {
  const shared = [...order, row('K/9|a|a|b', '设定：现金流量规则', '规则：资金流入视同销售', 'shared')]
  const cs = new Map([...cards, ['K/9|a|a|b', { ...shared.at(-1), body: '' }]])
  const r = audit({ build: { setting: S, order: shared } }, cs)
  assert.ok(!r.outside.some((f) => f.card === 'K/9|a|a|b'))
})

test('imported notation counts as defined; borrowed Cards are not audited; 沿用 … 的全部符号 replaces an own notation card (#211)', () => {
  const H = 'K/7|a'
  const own = H + '|a'
  const rows = [
    { address: 'K/4|a|a', facet: '设定', title: '设定：A', line: 'shared', import: 'K/4|a|a' },
    { address: 'K/4|a|a|a', facet: '符号表与读法', title: '符号表：A', line: 'shared', import: 'K/4|a|a' },
    { address: 'K/4|a|a|1', facet: '推导：A 的一步', title: '推导：A 的一步', line: 'shared', legacy: true },
    { address: own, facet: '设定', title: '设定：B', line: 'main' },
    { address: own + '|1', facet: '推导：B 的一步', title: '推导：B 的一步', line: 'main' },
  ]
  const bodies = {
    'K/4|a|a|a': '| 符号 | 含义 |\n|---|---|\n| $x$ | 产量 |',
    'K/4|a|a|1': '**本章设定**\n- 他模型自己的设定。\n记 $Z$ 为他模型的量。',
    [own + '|1']: '记 $x$ 为产量。',
    [own]: '**起点**\n- 原始设定。',
  }
  const cards = new Map(rows.map((r) => [r.address, { ...r, body: bodies[r.address] || '' }]))
  const r = audit({ build: { setting: own, order: rows } }, cards)
  assert.deepEqual(r.missing, [], 'an imported notation card serves the borrower')
  assert.deepEqual(r.notation, [], 'x is defined by the imported notation card; a borrowed card is not audited')
  assert.deepEqual(r.stated, [], 'a borrowed card states its own home model\'s settings')
  // Without the import, a 沿用 line in the setting replaces the own notation card.
  const bare = rows.filter((x) => x.line !== 'shared')
  const bind = new Map([...cards].filter(([a]) => !a.startsWith('K/4')))
  bind.set(own, { ...bind.get(own), body: '**起点**\n- 原始设定。\n\n沿用 [[K/4|a|a]] 的全部符号。' })
  assert.deepEqual(audit({ build: { setting: own, order: bare } }, bind).missing, [])
  bind.set(own, { ...bind.get(own), body: '**起点**\n- 原始设定。' })
  assert.equal(audit({ build: { setting: own, order: bare } }, bind).missing.length, 1)
})

// The stricter pass (2026-11-03): placement, symbol coverage, notation rows, card format, assumptions.
const H = 'K/2|a'
const P = H + '|a'
const strict = (rows, extra = {}) => {
  const order = rows.map(([address, facet, title, , line = 'side']) => ({ address, facet, title, line }))
  const cards = new Map(rows.map(([address, facet, title, body]) => [address, { facet, title, body }]))
  const parents = new Map(rows.map(([address]) => [address, address === P ? H : address.slice(0, address.lastIndexOf('|'))]))
  const relations = rows.flatMap(([from, , , body]) => [...(body || '').matchAll(/依赖 \[\[([^\]]+)\]\]/g)].map((x) => ({ from, to: x[1], kind: 'rests-on' })))
  return audit({ head: { address: extra.head || H }, build: { setting: extra.setting || P, order }, relations }, cards, parents)
}
const NOTE = '| 符号 | 含义 | 首次出现 |\n| --- | --- | --- |\n| $L$ | 工人数 | [[' + P + ']] |\n| $\\bar Z$ | 资本总量 | [[' + P + '|b]] |\n| $\\theta,\\Theta$ | 技术 | [[' + P + '|b]] |'
const good = [
  [P, '设定', '设定：工人与资本', '**起点**\n- 原始设定：x。\n\n**设定**\n1. 有 $L$ 个工人。', 'main'],
  [P + '|a', '符号表与读法', '符号表与读法', NOTE],
  [P + '|b', '设定：技术', '设定：技术与资本', '**起点**\n- 依赖 [[' + P + ']] 的设定：工人。\n\n**设定**\n1. 资本总量为 $\\bar Z$。\n2. 技术 $\\theta\\in\\Theta$。\n\n**说明**\n技术由企业选。'],
  [P + '|c', '假设 1', '假设 1：凹性', '**起点**\n- 依赖 [[' + P + '|b]] 的设定：技术。\n\n**假设**\n1. $L$ 与 $\\theta$ 上严格凹。'],
  [P + '|1', '第 1 章：直觉', '第 1 章：直觉', '在[[假设 1@' + P + '|c]]下，解唯一。', 'main'],
]

test('a clean strict model passes', () => {
  const r = strict(good)
  assert.equal(r.ok, true, JSON.stringify(r, null, 1))
})

test('place: the setting card is the first Side of the Model Card, the notation card the first Side of the setting card', () => {
  const r = strict(good.map(([a, ...x]) => [a.replace(P, H + '|b'), ...x.map((v) => typeof v === 'string' ? v.replaceAll(P, H + '|b') : v)]), { setting: H + '|b' })
  assert.deepEqual(r.place.map((f) => f.card), [H + '|b'])
  const moved = good.map(([a, f, t, b, l]) => [a === P + '|a' ? P + '|d' : a, f, t, b, l])
  assert.deepEqual(strict(moved).place.map((f) => f.card), [P + '|d'])
})

test('uncovered: every symbol a setting uses is in the notation card; indices in sub- and superscripts and \\text are not symbols', () => {
  const rows = good.map((r) => r[0] === P + '|b' ? [r[0], r[1], r[2], r[3] + '\n3. 产出 $Y^i=A_Z\\,\\bar Z^{\\alpha}$，$\\text{cost}$，$\\frac{dY}{dZ}$，$\\theta\'\\in\\mathbb R^K$。'] : r)
  const r = strict(rows)
  assert.deepEqual(r.uncovered.map((f) => [f.card, f.symbols]), [[P + '|b', ['Y', 'A', 'Z']]])
})

test('unused and first: a notation row names symbols some model card uses, and its first card is where the reader meets it', () => {
  const note = NOTE + '\n| $\\omega$ | 不再使用 | [[' + P + '|b]] |\n| $\\bar Z$ | 重复 | [[' + P + ']] |'
  const r = strict(good.map((r) => r[0] === P + '|a' ? [r[0], r[1], r[2], note] : r))
  assert.deepEqual(r.unused.map((f) => f.symbol), ['\\omega'])
  assert.deepEqual(r.first.map((f) => [f.symbol, f.listed, f.reads]), [['\\bar Z', P, P + '|b']])
})

test('unused: a row whose symbol is only an upright name ($\\mathrm{SQ}$) is used where a formula writes that name upright', () => {
  const note = NOTE + '\n| $\\mathrm{SQ}$ | 现状份额 | [[' + P + '|b]] |\n| $\\mathrm{ASQ}$ | 不再使用 | [[' + P + '|b]] |'
  const r = strict(good.map((r) => r[0] === P + '|a' ? [r[0], r[1], r[2], note] : r[0] === P + '|b' ? [r[0], r[1], r[2], r[3] + '\n份额 $\\mathrm{SQ}=a+b$。'] : r))
  assert.deepEqual(r.unused.map((f) => f.symbol), ['\\mathrm{ASQ}'])
  assert.deepEqual(r.first.filter((f) => f.symbol.includes('SQ')), [])
})

test('format: 起点 first, then 设定 (假设 for an assumption), then 说明; no local symbol or term table; no 依赖 outside 起点; title names the kind', () => {
  const rows = good.map((r) => {
    if (r[0] === P + '|b') return [r[0], r[1], '技术与资本', '**起点**\n- 依赖 [[' + P + ']] 的设定。\n\n资本总量为 $\\bar Z$。\n\n依赖 [[' + P + ']]：工人。\n\n| 符号 | 含义 |\n| --- | --- |\n| $\\bar Z$ | 资本 |']
    if (r[0] === P + '|c') return [r[0], r[1], r[2], '**起点**\n- 依赖 [[' + P + '|b]] 的设定。\n\n**设定**\n1. 凹。']
    return r
  })
  const r = strict(rows)
  const what = (a) => r.format.filter((f) => f.card === a).map((f) => f.what)
  assert.deepEqual(what(P + '|b'), ['title', 'section', 'depends', 'table'])
  assert.deepEqual(what(P + '|c'), ['section'])
})

test('format: an optional **直觉** section stands between 设定 (or 假设) and 说明, and nowhere else', () => {
  const intuition = '**直觉**\n- 是什么：资本是工厂的机器。\n- 为什么需要：没有它，产出不随投资变。\n- 怎样进入模型：资本进入生产函数。'
  const at = (b) => good.map((r) => r[0] === P + '|b' ? [r[0], r[1], r[2], b] : r)
  const base = '**起点**\n- 依赖 [[' + P + ']] 的设定：工人。\n\n**设定**\n1. 资本总量为 $\\bar Z$。\n2. 技术 $\\theta\\in\\Theta$。'
  const what = (b) => strict(at(b)).format.filter((f) => f.card === P + '|b').map((f) => f.what)
  assert.deepEqual(what(`${base}\n\n${intuition}\n\n**说明**\n技术由企业选。`), [])
  assert.deepEqual(what(`${base}\n\n${intuition}`), [])
  assert.deepEqual(what(`${base}\n\n**说明**\n技术由企业选。\n\n${intuition}`), ['section'])
  assert.deepEqual(what(`**起点**\n- 依赖 [[${P}]] 的设定：工人。\n\n${intuition}\n\n**设定**\n1. 资本总量为 $\\bar Z$。`), ['section'])
})

test('repeat: one assumption is stated in one card; cite: a card that names an assumption links its card', () => {
  const rows = [...good.slice(0, 4),
    [P + '|c|1', '假设 1：变体', '假设 1：在变体中', '**起点**\n- 依赖 [[' + P + '|c]] 的设定。\n\n**假设**\n1. $L$ 与 $\\theta$ 上严格凹。'],
    [P + '|1', '第 1 章：直觉', '第 1 章：直觉', '在假设 1 下，解唯一。\n由[[假设 1@' + P + '|c]]，解唯一。', 'main']]
  const r = strict(rows)
  assert.deepEqual(r.repeat.map((f) => [f.card, f.other]), [[P + '|c|1', P + '|c']])
  assert.deepEqual(r.cite.map((f) => [f.card, f.name]), [[P + '|1', '假设 1']])
  // A weaker assumption with its own number runs parallel to the one it weakens: not a repeat.
  const weaker = rows.map((x) => x[0] === P + '|c|1' ? [x[0], '假设 2', '假设 2：只对要素', x[3]] : x)
  assert.deepEqual(strict(weaker).repeat, [])
})

test('repeat: the TeX lines of a multi-line display equation are no statements (a variant system extends an equation)', () => {
  // The live case (liu2026managing/4|a): the joint first stage (4) extends the first stage (2).
  const two = String.raw`I _ {i m, t} ^ {\text {Toxic}} = \alpha Z _ {j, - i} ^ {\text {Toxic}} + \mathbf {X} _ {i, t} ^ {\prime} \delta + \gamma_ {m, \text {year} (t)} + \nu_ {i m, t}, \tag {2}`
  const four = String.raw`I _ {i m, t} ^ {\text {Toxic}} = \phi_ {\mathrm{T}} ^ {\text {Toxic}} Z _ {j, - i} ^ {\text {Toxic}} + \phi_ {\mathrm{P}} ^ {\text {Toxic}} Z _ {j, - i} ^ {\mathrm{P}} + \phi_ {\mathrm{C}} ^ {\text {Toxic}} Z _ {j, - i} ^ {\mathrm{C}} + \mathbf {X} _ {i, t} ^ {\prime} \delta^ {\text {Toxic}} + \gamma_ {m, \text {year} (t)} ^ {\text {Toxic}} + \nu_ {i m, t} ^ {\text {Toxic}}, \tag {4}`
  const rows = good.map((r) => r[0] === P
    ? [r[0], r[1], r[2], r[3] + '\n2. 第一阶段：\n\n$$\n' + two + '\n$$', r[4]]
    : r[0] === P + '|c'
      ? [P + '|c', '设定：联合', '设定：联合方程组', '**起点**\n- 依赖 [[' + P + '|b]] 的设定：第一阶段。\n\n**设定**\n1. 联合第一阶段：\n\n$$\n' + four + '\n$$']
      : r)
  assert.deepEqual(strict(rows).repeat, [])
  // A statement in words is still compared.
  const said = rows.map((r) => r[0] === P + '|c' ? [r[0], r[1], r[2], r[3] + '\n2. 有 $L$ 个工人，每个工人都在同一个团队里工作并且每周提交代码。'] : r)
    .map((r) => r[0] === P ? [r[0], r[1], r[2], r[3].replace('1. 有 $L$ 个工人。', '1. 有 $L$ 个工人，每个工人都在同一个团队里工作并且每周提交代码。'), r[4]] : r)
  assert.deepEqual(strict(said).repeat.map((f) => [f.card, f.other]), [[P + '|c', P]])
})

test('balance advice: an overloaded setting and a one-line setting; a one-line assumption stays its own card', () => {
  const many = '**起点**\n- 依赖 [[' + P + ']] 的设定。\n\n**设定**\n' + Array.from({ length: 11 }, (_, i) => `${i + 1}. 第 ${i} 条，$L$。`).join('\n')
  const one = '**起点**\n- 依赖 [[' + P + ']] 的设定。\n\n**设定**\n1. 时点是长期，$L$ 不变。'
  const r = strict([...good.map((r) => r[0] === P + '|b' ? [r[0], r[1], r[2], many] : r), [P + '|d', '设定：时点', '设定：长期', one]])
  assert.deepEqual(r.balance.map((f) => [f.card, f.what]), [[P + '|b', 'heavy'], [P + '|d', 'light']])
  assert.equal(r.format.length, 0)
})

test('an empirical model: the data tree and the specification ladder (docs/empirical-models-proposal.md §9.2)', async () => {
  const { auditEmpirical } = await import('./check-settings.mjs')
  const H = 'K/5|c'
  const o = (address, role, line = 'side') => ({ address, role, line, facet: role, title: role })
  const m = {
    level: 'empirical', head: { address: H },
    build: {
      order: [o(H + '|a', 'data', 'main'), o(H + '|a|a', 'variables'), o(H + '|a|1', 'design', 'main'), o(H + '|a|1|a', 'assumption'),
        o(H + '|a|2', 'spec', 'main'), o(H + '|a|2|a', 'spec'), o(H + '|a|3', 'chapter', 'main'), o(H + '|a|3|a', 'estimate'), o(H + '|a|3|b', 'spec'), o(H + '|a|4', 'assumption')],
      variable_uncovered: [{ address: H + '|a|2', symbol: 'Z', fix: 'Z has no row' }],
      estimate_unbound: [], spec_unbound: [], test_unbound: [], empirical_shape: [],
    },
  }
  const cards = new Map([
    [H + '|a|a', { body: '| 变量 | 含义 |\n| --- | --- |\n| $y_{it}$ | 结果 |\n| $\\beta$ | 系数 |\n| $W$ | 未用 |' }],
    [H + '|a|2', { body: '**估计式**\n$$ y_{it} = \\beta X_{it} + Z $$' }],
    [H + '|a|2|a', { body: '**相对基准的改动**\n加入控制变量。' }],
    [H + '|a|3|b', { body: '**估计式**\n书中没有写出估计式。' }],
  ])
  const r = auditEmpirical(m, cards)
  assert.equal(r.place.length, 0)
  assert.deepEqual(r.uncovered.map((x) => x.symbol), ['Z'])
  assert.deepEqual(r.unused.map((x) => x.symbol), ['W'])
  assert.deepEqual(r.variant_change.map((x) => x.card), [H + '|a|3|b'])
  assert.deepEqual(r.spec_in_chapter.map((x) => x.card), [H + '|a|3|b'])
  assert.deepEqual(r.assumption.map((x) => x.card), [H + '|a|4'])
  assert.equal(r.ok, false)
})

test('an empirical model: every specification states its equation in **估计式**; "书中没有写出估计式" is no answer', async () => {
  const { auditEmpirical } = await import('./check-settings.mjs')
  const H = 'K/4|a'
  const o = (address, role, line = 'side') => ({ address, role, line, facet: role, title: role })
  const m = {
    level: 'empirical', head: { address: H },
    build: { order: [o(H + '|a', 'data', 'main'), o(H + '|a|a', 'variables'), o(H + '|b', 'spec', 'main'), o(H + '|b|a', 'spec'), o(H + '|b|b', 'spec'), o(H + '|b|c', 'spec'), o(H + '|b|d', 'spec')],
      variable_uncovered: [], estimate_unbound: [], spec_unbound: [], test_unbound: [], empirical_shape: [] },
  }
  const cards = new Map([
    [H + '|a|a', { body: '| 变量 | 含义 |\n| --- | --- |\n| $y$ | 结果 |' }],
    [H + '|b', { body: '**估计式**\n$$\ny = \\beta x\n$$\n\n**说明**\n…' }],
    [H + '|b|a', { body: '**相对基准的改动**\n加入控制变量。\n\n**估计式**\n原书没有写出本规格的估计式。本卡按正文式 (1) 补写：\n$$ y = \\beta x + \\gamma z $$' }],
    [H + '|b|b', { body: '**相对基准的改动**\n换样本。\n\n**估计式**\n书中没有写出估计式。' }],
    [H + '|b|c', { body: '**相对基准的改动**\n换样本。\n\n**说明**\n同 $y$。' }],
    [H + '|b|d', { body: '**相对基准的改动**\n加年份。\n\n**估计式**\n$y=\\beta x+\\delta_t$（补：书中未写）' }],
  ])
  const r = auditEmpirical(m, cards)
  assert.deepEqual(r.equation.map((x) => x.card), [H + '|b|b', H + '|b|c', H + '|b|d'])
  assert.equal(r.ok, false)
})

test('an empirical model: a Greek letter written in prose uses its 变量表 row', async () => {
  // becker2025division/6|g on the live box (2026-11-09): the 参数 cards write σ, γ and θ in prose, and the
  // check called the rows $\sigma$, $\gamma$ and $\hat \theta$ unused.
  const { auditEmpirical } = await import('./check-settings.mjs')
  const H = 'K/6|g'
  const o = (address, role, line = 'side') => ({ address, role, line, facet: role, title: role })
  const m = {
    level: 'empirical', head: { address: H },
    build: { order: [o(H + '|a', 'data', 'main'), o(H + '|a|a', 'variables'), o(H + '|a|4|c', 'parameter'), o(H + '|a|4|d', 'parameter')], variable_uncovered: [] },
  }
  const cards = new Map([
    [H + '|a|a', { body: '| 变量 | 含义 |\n| --- | --- |\n| $\\sigma$ | 弹性 |\n| $\\hat \\theta$ | 截断点 |\n| $\\eta$ | 未用 |' }],
    [H + '|a|4|c', { body: '需求弹性 σ 的估计值是 5.666。' }],
    [H + '|a|4|d', { body: '截断点 ln θ0* 的估计值。' }],
  ])
  assert.deepEqual(auditEmpirical(m, cards).unused.map((x) => x.symbol), ['\\eta'])
})

test('an empirical model: the data tree names its premises first, and every assumption is a Side of the design', async () => {
  // hansen2021demand/5|c|e on the live box (2026-11-09): the folded 测量 cards had no **起点**, and |a|d rested on
  // its later sibling |a|g. ebrill2001modern/5|a: 假设 2 stood as the Direct successor of 假设 1.
  const { auditEmpirical } = await import('./check-settings.mjs')
  const H = 'K/5|c'
  const o = (address, role, line = 'side') => ({ address, role, line, facet: role, title: role })
  const m = {
    level: 'empirical', head: { address: H },
    build: {
      order: [o(H + '|a', 'data', 'main'), o(H + '|a|a', 'variables'), o(H + '|a|b', 'sample'), o(H + '|a|c', 'measure'), o(H + '|a|d', 'measure'),
        o(H + '|a|1', 'design', 'main'), o(H + '|a|1|a', 'assumption'), o(H + '|a|1|a|1', 'assumption'), o(H + '|a|1|b', 'assumption')],
      variable_uncovered: [],
    },
  }
  const cards = new Map([
    [H + '|a|a', { body: '| 变量 | 含义 |\n| --- | --- |' }],
    [H + '|a|b', { body: '子样本。\n\n**起点**\n- 依赖 [[K/5|c|a]]：这些数据的子样本。' }],
    [H + '|a|c', { body: '一个测量。\n依赖 [[K/5|c|a|d]]：用到那套度量。' }],
    [H + '|a|d', { body: '度量框架。\n\n**起点**\n- 依赖 [[K/5|c|a]]：读这些文本。' }],
  ])
  const r = auditEmpirical(m, cards)
  assert.deepEqual(r.start.map((x) => x.card), [H + '|a|c'])
  assert.deepEqual(r.order.map((x) => x.card), [H + '|a|c'])
  assert.deepEqual(r.assumption.map((x) => x.card), [H + '|a|1|a|1'])
  assert.equal(r.ok, false)
})

test('first: a bare symbol is not met inside a longer row symbol of the same notation card (β inside β_R)', () => {
  const note = NOTE + '\n| $\beta_R$ | 链条系数 | [[' + P + '|b]] |\n| $\beta$ | 第一阶段系数 | [[' + P + '|c]] |'
  const rows = good.map((r) => {
    if (r[0] === P + '|a') return [r[0], r[1], r[2], note]
    if (r[0] === P + '|b') return [r[0], r[1], r[2], r[3] + '\n3. 链条 $C=\beta_R L$。']
    if (r[0] === P + '|c') return [r[0], r[1], r[2], r[3] + '\n2. 第一阶段 $L=\beta\theta$。']
    return r
  })
  const r = strict(rows)
  assert.deepEqual(r.first, [], JSON.stringify(r.first))
  assert.deepEqual(r.unused, [])
  assert.ok(!JSON.stringify(r.introduces.find((x) => (x.card || x.address) === P + '|b') || {}).includes('\\beta"'), JSON.stringify(r.introduces))
})

test('an empirical model: a card another model lends (an imported block) is audited in its home model, not here', async () => {
  const { auditEmpirical } = await import('./check-settings.mjs')
  const H = 'K/5|b'
  const o = (address, role, line = 'side', extra = {}) => ({ address, role, line, facet: role, title: role, ...extra })
  const m = {
    level: 'empirical', head: { address: H },
    build: {
      order: [o('K/5|a|a', 'setting', 'shared', { import: 'K/5|a|a|1|a' }), o('K/5|a|a|c', 'assumption', 'shared', { import: 'K/5|a|a|1|a' }),
        o(H + '|a', 'data', 'main'), o(H + '|a|a', 'variables'), o(H + '|a|1', 'design', 'main'), o(H + '|a|1|a', 'assumption'),
        o(H + '|a|2', 'spec', 'main'), o(H + '|a|3', 'chapter', 'main')],
      estimate_unbound: [], spec_unbound: [], test_unbound: [], empirical_shape: [],
    },
  }
  const cards = new Map([[H + '|a|a', { body: '| 变量 | 含义 |\n| --- | --- |' }]])
  const r = auditEmpirical(m, cards)
  assert.deepEqual(r.assumption, [], JSON.stringify(r.assumption))
})

test('an environment name and an array column spec are not symbols (\begin{array}{l l})', () => {
  assert.deepEqual(baseSymbols(String.raw`y = \left\{ \begin{array}{l l} x & \text {if} I = 1 \\ w & \text {if} I = 0 \end{array} \right.`), ['y', 'x', 'I', 'w'])
  assert.deepEqual(baseSymbols(String.raw`\left( \begin{array}{c c c} a & b \\ c & d \end{array} \right)`), ['a', 'b', 'c', 'd'])
})

test('Astra M4: dotted assumption labels (假设 1.2) and 1-hop 沿用 notation cards pass audit', () => {
  const H = 'K/9|a'
  const S = H + '|a'
  const o = (address, facet, line = 'side', extra = {}) => ({ address, facet, line, ...extra })
  const m = {
    level: 'formal', head: { address: H },
    build: {
      setting: S,
      order: [
        o(S, '设定', 'main'),
        o(S + '|a', '符号表与读法'),
        o(S + '|b', '假设 1.2：单调性'),
        o(S + '|1', '第 1 章：主结果', 'main'),
      ],
    },
    relations: [{ from: S + '|b', to: S, kind: 'rests-on' }],
  }
  const cards = new Map([
    [S, { title: '设定：基础环境', body: '**起点**\n原始设定。\n\n**设定**\n产出为 $y$，记 $z := 2y$。\n\n**说明**\n无。' }],
    [S + '|a', { title: '符号表与读法', body: '沿用 [[K/1|a|a|a]] 的全部符号。' }],
    [S + '|b', { title: '假设 1.2：单调性', body: '**起点**\n- 依赖 [[' + S + ']]。\n\n**假设**\n效用对 $y$ 递增。\n\n**说明**\n无。' }],
    [S + '|1', { title: '第 1 章：主结果', body: '结论见 [[K/9|a|a|b]]。' }],
    ['K/1|a|a|a', { title: '符号表与读法', body: '| 符号 | 含义 | 首次出现 |\n| --- | --- |\n| $y$ | 产出 | [[K/1|a|a]] |\n| $z$ | 派生量 | [[K/1|a|a]] |' }],
  ])
  const r = audit(m, cards)
  assert.deepEqual(r.format, [], JSON.stringify(r.format))
  assert.deepEqual(r.notation, [], JSON.stringify(r.notation))
  assert.deepEqual(r.uncovered, [], JSON.stringify(r.uncovered))
})

test('Astra P5 fixes: prose 依赖 inside 起点, 假设 1.2 citation, setting-tree 基准/边界, Criterion 作用域, and wrong 沿用 target', () => {
  const H = 'K/8|a'
  const S = H + '|a'
  const o = (address, facet, line = 'side', extra = {}) => ({ address, facet, line, ...extra })
  const m = {
    level: 'formal', head: { address: H },
    build: {
      setting: S,
      order: [
        o(S, '设定', 'main'),
        o(S + '|a', '符号表与读法'),
        o(S + '|b', '假设 1.2：单调性'),
        o(S + '|c', '判据：竞争均衡'),
        o(S + '|d', '基准：无摩擦基准'),
        o(S + '|e', '边界：正则性边界'),
        o(S + '|1', '第 1 章：主结果', 'main'),
      ],
    },
    relations: [
      { from: S + '|b', to: S, kind: 'rests-on' },
      { from: S + '|c', to: S, kind: 'rests-on' },
    ],
  }
  const cards = new Map([
    [S, { title: '设定：基础环境', body: '**起点**\n原始设定。\n\n**设定**\n产出为 $y$。\n\n**说明**\n无。' }],
    [S + '|a', { title: '符号表与读法', body: '| 符号 | 含义 | 首次出现 |\n| --- | --- | --- |\n| $y$ | 产出 | [[' + S + ']] |' }],
    [S + '|b', { title: '假设 1.2：单调性', body: '**起点**\n依赖 [[' + S + ']] 的基础环境。\n\n**假设**\n效用对 $y$ 递增。\n\n**说明**\n无。' }],
    [S + '|c', { title: '判据：竞争均衡', body: '**起点**\n- 依赖 [[' + S + ']]。\n\n**判据**\n市场出清。\n\n**作用域**\n基准两国情形。\n\n**说明**\n见第 1 章。' }],
    [S + '|d', { title: '基准：无摩擦基准', body: '**基准**\n零摩擦。' }],
    [S + '|e', { title: '边界：正则性边界', body: '**边界**\n仅限于光滑效用。' }],
    [S + '|1', { title: '第 1 章：主结果', body: '在假设 1.2 下成立。' }],
  ])
  const r = audit(m, cards)
  assert.deepEqual(r.inside, [], 'setting-tree 基准 and 边界 are allowed')
  assert.deepEqual(r.format, [], 'plain prose 依赖 inside **起点** and Criterion with **作用域** pass')
  assert.deepEqual(r.cite.map((x) => x.name), ['假设 1.2'], 'bare 假设 1.2 citation is caught')

  // Criterion missing **作用域** fails format (matching FM2)
  const badCrit = new Map(cards)
  badCrit.set(S + '|c', { title: '判据：竞争均衡', body: '**起点**\n- 依赖 [[' + S + ']]。\n\n**判据**\n市场出清。' })
  assert.ok(audit(m, badCrit).format.some((f) => f.card === S + '|c' && f.what === 'section'))

  // Wrong-role 沿用 target (pointing to a Setting card instead of a Notation card) is flagged
  const badBorrow = new Map(cards)
  badBorrow.set(S + '|a', { title: '符号表与读法', body: '沿用 [[K/1|a|a]] 的全部符号。' })
  badBorrow.set('K/1|a|a', { facet: '设定', title: '设定：他模型环境', body: '**起点**\n原始设定。\n\n**设定**\n| 符号 | 含义 |\n| --- | --- |\n| $y$ | 产出 |' })
  assert.ok(audit(m, badBorrow).format.some((f) => f.what === 'notation_target'))

  // Round 2 Astra regressions:
  // 1) Bare citations `假设 B:`, `假设 B.`, and Chinese numeral `假设一 成立` are all caught
  const mCite = {
    ...m,
    build: {
      ...m.build,
      order: [...m.build.order, o(S + '|f', '假设 B：单调性'), o(S + '|g', '假设一：完备性')],
    },
    relations: [...m.relations, { from: S + '|f', to: S, kind: 'rests-on' }, { from: S + '|g', to: S, kind: 'rests-on' }],
  }
  const cCite = new Map(cards)
  cCite.set(S + '|f', { title: '假设 B：单调性', body: '**起点**\n- 依赖 [[' + S + ']]。\n\n**假设**\n单调。' })
  cCite.set(S + '|g', { title: '假设一：完备性', body: '**起点**\n- 依赖 [[' + S + ']]。\n\n**假设**\n市场完备。' })
  cCite.set(S + '|1', { title: '第 1 章：主结果', body: '由假设 B: 结论一；见假设 B. 且在假设一 成立时成立。' })
  const rCite = audit(mCite, cCite)
  assert.deepEqual(rCite.cite.map((x) => x.name).sort(), ['假设 B', '假设 一'].map((x) => x.replace(' ', ' ')).map((x) => x === '假设 一' ? '假设 一' : x))

  // 2) Symbol row lacking an ordinary 3rd-column 首次出现 Link (plain text OR Term link [[label@addr]]) is caught in `first`
  const cNoFirst = new Map(cards)
  cNoFirst.set(S + '|a', { title: '符号表与读法', body: '| 符号 | 含义 | 首次出现 |\n| --- | --- | --- |\n| $y$ | 参见 [[' + S + ']] | [[产出@' + S + ']] |' })
  assert.ok(audit(m, cNoFirst).first.some((f) => f.symbol === 'y' && f.listed === null))

  // 3) Pending Notation import in build.closure defers `missing` in Stage 2 (matching check-model --stage settings)
  const mPendingNot = {
    ...m,
    build: {
      setting: S,
      order: [o(S, '设定', 'main'), o(S + '|1', '第 1 章：主结果', 'main')],
      closure: [{ from: S, to: 'K/1|a|a|a', card: { type: 'model', facet: '符号表与读法', home_role: 'notation', models: ['K/1|a'] } }],
    },
    relations: [],
  }
  const cPendingNot = new Map([
    [S, { title: '设定：基础环境', body: '**起点**\n原始设定。\n\n**设定**\n产出为 $y$。\n\n**说明**\n无。' }],
    [S + '|1', { title: '第 1 章：主结果', body: '结论。' }],
  ])
  const rPend = audit(mPendingNot, cPendingNot)
  assert.deepEqual(rPend.missing, [])
  assert.equal(rPend.deferred_missing.length, 1)
  assert.equal(rPend.ok, true)
})

test('empirical Stage 2 audit defers Stage 3 evidence-spine faults (estimate_unbound, test_unbound, missing-estimate shape)', async () => {
  const { auditEmpirical } = await import('./check-settings.mjs')
  const H = 'K/6|a'
  const o = (address, role, line = 'side') => ({ address, role, line, facet: role, title: role })
  const m = {
    level: 'empirical', head: { address: H },
    build: {
      order: [o(H + '|a', 'data', 'main'), o(H + '|a|a', 'variables'), o(H + '|a|1', 'spec', 'main')],
      variable_uncovered: [],
      empirical_shape: [{ address: H, lacks: '估计', fix: 'holds zero 估计 parts' }],
      spec_unbound: [],
      estimate_unbound: [{ address: H + '|a|2|a', fix: 'Stage 3 estimate' }],
      test_unbound: [{ address: H + '|a|2|a|a', fix: 'Stage 3 test' }],
    },
  }
  const cards = new Map([
    [H + '|a|a', { body: '| 变量 | 含义 |\n| --- | --- |\n| $y$ | 结果 |' }],
    [H + '|a|1', { body: '**估计式**\n$$y = 1$$' }],
  ])
  const r = auditEmpirical(m, cards)
  assert.equal(r.ok, true)
  assert.equal(r.deferred_roles.length, 3)
})
