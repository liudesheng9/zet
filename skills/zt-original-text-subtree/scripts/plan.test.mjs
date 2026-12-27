// node --test plan.test.mjs
import test from 'node:test'
import assert from 'node:assert/strict'
import { parseSource } from './parse.mjs'
import { buildPlan, unplaced, markRe } from './plan.mjs'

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

// ---------- the five-book rules (2026-12-12) ----------

test('a drop cap is glued to a paragraph that lost its letter, and left out where the text keeps it', () => {
  const src = '# T\n\n# 题\n\n![](images/a.jpg)\n\nfter the battle the army withdrew from the coast and waited for the spring before it marched north again into the hills, where the old roads still ran between the villages and the forts that guarded them.\n\n战后军队从海岸撤退，等待春天再向北进入山地。这是一段足够长的中文译文，用来与英文配对。\n\n# Next\n\n# 下一节\n\n![](images/t.jpg)\n\nThere is an old legend that tells of a band of young men who hid in a cave and slept there for many years before they woke, and who found on waking that the city they knew had changed its faith and its rulers.\n\n有一个古老的传说，讲述一群年轻人躲进山洞沉睡多年后才醒来的故事，这里也是一段中文。\n'
  const ORN = new Set()
  const plan = buildPlan(parseSource(src), { ...spec, dropCaps: true }, { 'a.jpg': 'a'.repeat(64), 't.jpg': 'b'.repeat(64) }, ORN, { 'a.jpg': 8600, 't.jpg': 8500 })
  const ps = plan.filter((n) => n.kind === 'p')
  assert.match(ps[0].body, /^!\[\]\(artifact:a{64}\)fter the battle/)
  assert.ok(!plan.some((n) => n.kind === 'figure'))
  assert.ok(ORN.has('t.jpg'))
  assert.match(ps[1].body, /^There is an old legend/)
})

test("a chapter's Notes section: one note a number, a reprint stands beside its twin, a heading may carry the mark", () => {
  const src = ['# Chapter 1', '', '# 第 1 章', '', '# Kings$^{1}$', '', '# 诸王$^{1}$', '',
    'The first king ruled long.$^{2}$ His son did not.$^{3}$', '', '第一位国王统治很久。$^{2}$ 他的儿子不然。$^{3}$', '',
    '# Notes', '', '# 注释', '',
    '1 On kings see Smith.\\\n2 Jones, Kings, 4.\\\n3 For the son, see Brown, Sons, 12–', '', '1 关于诸王见 Smith。\\\n2 Jones，《诸王》，4。\\\n3 关于其子，见 Brown，《诸子》，12–', '',
    '14 and passim.', '', '14 及各处。', '',
    '2. Jones, *Kings*, 4.', '', '2. Jones，《诸王》，4。', ''].join('\n')
  const plan = buildPlan(parseSource(src), { ...spec, notesHeading: 'Notes' }, {})
  const by = Object.fromEntries(plan.map((n) => [n.id, n]))
  const notes = plan.filter((n) => n.kind === 'note')
  assert.deepEqual(notes.map((n) => n.mark), ['1', '2', '3', '2'])
  assert.equal(by[notes[0].parent].kind, 'chapter') // the mark is in the title heading
  const p = plan.find((n) => n.kind === 'p')
  assert.deepEqual(notes.slice(1).map((n) => n.parent), [p.id, p.id, p.id])
  assert.match(notes[2].body, /12– 14 and passim\.\n\n3 关于其子[\s\S]*14 及各处。$/) // a page cut it: joined, English then Chinese
  assert.ok(!notes[0].body.endsWith('\\'))
  assert.equal(plan.find((n) => n.kind === 'chapter').title, '第 1 章 诸王')
})

test('numbered footnotes: English-then-Chinese runs pair by number; a numbered verse is no note; loose lines need a real mark', () => {
  const src = ['# T', '', '# 题', '',
    'A first claim.$^{7}$ A second claim.$^{8}$', '', '第一个主张。$^{7}$ 第二个主张。$^{8}$', '',
    '7. See Ames.', '', '8. See Bell.', '', '7. 见 Ames。', '', '8. 见 Bell。', '',
    '8. To a man whose gifts do not elude us,\n    whom God has made victorious,', '', '8. 致那位其馈赠从不避开我们的人，\n    真主使他得胜，', '',
    '9 Not a note: no mark nine stands on this page.', '', '9 不是注：本页没有九号标记。', ''].join('\n')
  const plan = buildPlan(parseSource(src), { ...spec, numberedNotes: 'loose' }, {})
  const notes = plan.filter((n) => n.kind === 'note')
  assert.deepEqual(notes.map((n) => n.mark), ['7', '8'])
  assert.match(notes[0].body, /^7\. See Ames\.\n\n7\. 见 Ames。$/)
  assert.match(notes[1].body, /^8\. See Bell\.\n\n8\. 见 Bell。$/)
  assert.equal(plan.filter((n) => n.kind === 'p').length, 3) // the paragraph, the verse, the unmarked line
})

test('a figure moves to the paragraph after it that cites it; a map cited by a heading hangs on the heading', () => {
  const src = ['# T', '', '# 题', '', 'The walls stood high.', '', '城墙高耸。', '',
    '![](images/w.jpg)', '', 'Figure 2.1 The walls.', '', '图 2.1 城墙。', '',
    'They were built in stone (fig. 2.1).', '', '它们用石头建成（图 2.1）。', '',
    '# The Coast (Map 2.1)', '', '# 海岸（地图 2.1）', '', 'The coast was long.', '', '海岸很长。', '',
    '![](images/m.jpg)', '', 'MAP 2.1 The coast.', '', '地图 2.1 海岸。', ''].join('\n')
  const plan = buildPlan(parseSource(src), spec, { 'w.jpg': 'c'.repeat(64), 'm.jpg': 'd'.repeat(64) })
  const by = Object.fromEntries(plan.map((n) => [n.id, n]))
  const [fig, map] = plan.filter((n) => n.kind === 'figure')
  assert.match(by[fig.parent].body, /fig\. 2\.1/)
  assert.ok(plan.indexOf(fig) > plan.indexOf(by[fig.parent])) // written after its host
  assert.equal(by[map.parent].kind, 'section')
})

test('an edited volume: bare number line, translated author line, a heading broken in two, a verbatim part, a preface', () => {
  const src = ['DISCOURSES', '', '《论说集》', '', 'BOOK I.', '', '第一卷', '',
    '# PREFACE.', '', '# 序言', '', 'Men praise the past and blame the present, and they are not always right in doing so, for they judge the times they did not see by what they have heard of them, and the times they see by what they suffer in them.', '', '人们赞美过去。', '',
    'CHAPTER IX.—That to give new Institutions to a State', '', '第九章——为一个国家赋予新的', '',
    '# must be the work of one Man.', '', '# 制度，必须由一人完成。', '', 'It may be thought by some that I have gone too far into Roman history before I have spoken of the founders of states, and of those who gave them their laws and their first institutions and their religion.', '', '人们或许认为。', '',
    '4', '', '# Persian Lords', '', '# 波斯领主', '', 'Touraj Daryaee, University of California', '', 'Touraj Daryaee，加利福尼亚大学', '',
    'The lords cooperated.', '', '领主们合作。', ''].join('\n')
  const lines = src.split('\n'), at = (s) => lines.indexOf(s) + 1
  const spec2 = { title: { en: 'D', zh: '论' }, titlePageEnd: 0, numberInTitle: true, authorLine: true, divisions: [
    { key: 'b1', kind: 'part', verbatim: true, from: 1, to: at('# PREFACE.') - 1, label: '第一卷', zh: '' },
    { key: 'pref', kind: 'chapter', n: 0, from: at('# PREFACE.'), to: at('CHAPTER IX.—That to give new Institutions to a State') - 1, title: '第一卷 序言', label: 'I.序' },
    { key: 'c9', kind: 'chapter', n: 9, from: at('CHAPTER IX.—That to give new Institutions to a State'), to: at('4') - 1, label: 'I.9' },
    { key: 'c4', kind: 'chapter', n: 4, from: at('4'), to: 1e9 }] }
  const ps = parseSource(src)
  const plan = buildPlan(ps, spec2, {})
  const part = plan.find((n) => n.kind === 'part')
  assert.match(part.body, /^DISCOURSES\n\n《论说集》[\s\S]*BOOK I\./)
  const [pref, c9, c4] = plan.filter((n) => n.kind === 'chapter')
  assert.equal(pref.title, '第一卷 序言')
  assert.match(pref.body, /^\*\*PREFACE\.\*\*/)
  assert.equal(c9.title, '第 9 章 为一个国家赋予新的制度，必须由一人完成。')
  assert.match(c9.body, /^\*\*CHAPTER IX\.—That to give new Institutions to a State must be the work of one Man\.\*\*/)
  assert.equal(c4.title, '第 4 章 波斯领主')
  assert.match(c4.body, /^\*\*4\*\*[\s\S]*Touraj Daryaee, University of California\n\nTouraj Daryaee，加利福尼亚大学$/)
  assert.ok(plan.some((n) => n.kind === 'p' && n.num === 'I.9·1'))
  assert.deepEqual(unplaced(ps, plan).map((p) => p.en), [])
})

test('a notes zone out of step with its translation loses no Chinese line; a bilingual table keeps both tables', () => {
  const src = ['# Chapter 1', '', '# 第 1 章', '', '# Forts', '', '# 要塞', '',
    'The walls stood.$^{1}$ The gates held.$^{2}$', '', '城墙矗立。$^{1}$ 城门坚守。$^{2}$', '',
    '<table><tr><td>miṣr</td><td>garrison city</td></tr></table>', '', '<table><tr><td>miṣr</td><td>驻军城市</td></tr></table>', '',
    '# Notes', '', '# 注释', '',
    '1. Gough, Anavarza, 85.', '', '2. 见 Burdj 条。', '',
    '2 Ṭa., i, 2805 though the number is doubtful.', '', 'Ṭa., i, 2805，不过这个数字可疑。', ''].join('\n')
  const ps = parseSource(src)
  const plan = buildPlan(ps, { ...spec, notesHeading: 'Notes' }, {})
  const notes = plan.filter((n) => n.kind === 'note')
  assert.deepEqual(notes.map((n) => n.mark), ['1', '2'])
  assert.equal(notes[0].body, '1. Gough, Anavarza, 85.') // its Chinese is a note ahead: not paired with it
  assert.ok(plan.some((n) => n.kind === 'p' && n.body === '2. 见 Burdj 条。')) // ... but kept, as a Chinese-only Card
  assert.match(notes[1].body, /2805 though[\s\S]*\n\nṬa\., i, 2805，不过/) // one note, Chinese without its number: paired
  const t = plan.find((n) => n.kind === 'table')
  assert.match(t.body, /garrison city[\s\S]*驻军城市/)
})

test('two notes on one line are cut at the next mark, unless that number has a line of its own (glued body text)', () => {
  const src = ['# T', '', '# 题', '',
    'Money moved.$^{1}$ Trade grew.$^{2}$ Rule held.$^{3}$', '', '钱流动。$^{1}$ 贸易增长。$^{2}$ 统治稳固。$^{3}$', '',
    '$^{1}$ Spufford, 137. $^{2}$ Spufford, 251.', '', '$^{1}$ Spufford，137。 $^{2}$ Spufford，251。', '',
    '$^{3}$ Ibid., 2928. the body went on $^{4}$ In 643 the district grew.', '', '$^{3}$ 同上，2928。正文续 $^{4}$ 643 年该区扩大。', '',
    '$^{4}$ Ibid., 2478.', '', '$^{4}$ 同上，2478。', ''].join('\n')
  const plan = buildPlan(parseSource(src), spec, {})
  const notes = plan.filter((n) => n.kind === 'note')
  assert.deepEqual(notes.map((n) => n.mark), ['1', '2', '3', '4'])
  assert.match(notes[1].body, /^\$\^\{2\}\$ Spufford, 251\.\n\n\$\^\{2\}\$ Spufford，251。$/)
  assert.match(notes[2].body, /In 643 the district grew\./) // the glued text stays with note 3
  assert.match(notes[3].body, /2478/)
  const p = plan.find((n) => n.kind === 'p')
  assert.deepEqual(notes.slice(0, 3).map((n) => n.parent), [p.id, p.id, p.id])
})

test('an endnotes section: an escaped period, an indented number, a Chinese note whose English the source lost', () => {
  const src = ['# CHAPTER I', '', '# 第一章', '',
    'Syria lay north.$^{1}$ Its towns were old.$^{2}$ The tribes moved.$^{3}$', '', '叙利亚在北方。$^{1}$ 其城镇古老。$^{2}$ 部落迁移。$^{3}$', '',
    '# NOTES', '', '# 注释', '', '# CHAPTER I', '', '# 第一章', '',
    '1\\. See Wirth, Syrien.\n   2 The reason is plain.', '', '1 见 Wirth，Syrien。\n   2 原因很清楚。\n3 Ibn Saʿd，第 5 页。', ''].join('\n')
  const lines = src.split('\n'), at = (s) => lines.indexOf(s) + 1
  const spec2 = { title: { en: 'C', zh: '征' }, titlePageEnd: 0, numberedNotes: 'loose', divisions: [
    { key: 'c1', kind: 'chapter', n: 1, from: 1, to: at('# NOTES') - 1 },
    { key: 'notes', kind: 'notes', from: at('# NOTES'), to: 1e9, label: '注释', sections: { 'CHAPTER I': 'c1' } }] }
  const ps = parseSource(src)
  const plan = buildPlan(ps, spec2, {})
  const notes = plan.filter((n) => n.kind === 'note')
  assert.deepEqual(notes.map((n) => n.mark), ['1', '2', '3'])
  const p = plan.find((n) => n.kind === 'p')
  assert.deepEqual(notes.map((n) => n.parent), [p.id, p.id, p.id])
  assert.match(notes[1].body, /2 The reason is plain\.\n\n\s*2 原因很清楚。$/)
  assert.equal(notes[2].body, '3 Ibn Saʿd，第 5 页。') // the Chinese stands as the note
  assert.deepEqual(unplaced(ps, plan), [])
})

test('a numbered note line printed before the paragraph that carries its mark hangs on that paragraph', () => {
  const src = ['# T', '', '# 题', '', 'Before the war the towns were quiet.', '', '战前各城镇很平静。', '',
    '12. Smith, War, 4.', '', '12. Smith，《战争》，4。', '',
    'The war began.$^{12}$ It ended soon.', '', '战争开始了。$^{12}$ 很快结束。', ''].join('\n')
  const plan = buildPlan(parseSource(src), { ...spec, numberedNotes: 'loose' }, {})
  const by = Object.fromEntries(plan.map((n) => [n.id, n]))
  const [note] = plan.filter((n) => n.kind === 'note')
  assert.equal(note.mark, '12')
  assert.match(by[note.parent].body, /The war began/)
})

test('a subtitle joins its title with a colon; a title override keeps a number the English title lacks', () => {
  const src = ['# Introduction', '', '# 导论', '', '# Trade in the Caliphate', '', '# 哈里发国的贸易', '',
    'Fanny Bessard', '', 'Trade grew fast across the provinces of the caliphate.', '', '贸易在哈里发国各省迅速增长。', ''].join('\n')
  const spec2 = { title: { en: 'L', zh: '土' }, titlePageEnd: 0, authorLine: true, divisions: [
    { key: 'c12', kind: 'chapter', n: 12, from: 1, to: 1e9, titleHeadings: 2, subtitle: true, title: '第 12 章 导论：哈里发国的贸易' }] }
  const plan = buildPlan(parseSource(src), spec2, {})
  const c = plan.find((n) => n.kind === 'chapter')
  assert.equal(c.title, '第 12 章 导论：哈里发国的贸易')
  assert.match(c.body, /^\*\*12\*\*\n\n\*\*Introduction: Trade in the Caliphate\*\*\n\n\*\*导论：哈里发国的贸易\*\*\n\nFanny Bessard$/)
})

test('a reprinted note block whose Chinese runs a note ahead: the stray Chinese joins the English note left without one', () => {
  const src = ['# T', '', '# 题', '',
    'Silk was taxed.$^{1}$ Dyes were controlled.$^{2}$ Officials were paid in silk.$^{3}$', '', '丝绸被征税。$^{1}$ 染料受控制。$^{2}$ 官员以丝绸支付报酬。$^{3}$', '',
    '1 Dunn, Towns.\n2 Dunn, Silk.\n3 Becker, Opera, 204.', '', '',
    '1 Dunn, Towns.\n2 Dunn, Silk.', '', '3 Becker，《著作集》，204。', ''].join('\n')
  const plan = buildPlan(parseSource(src), { ...spec, numberedNotes: 'loose' }, {})
  const n3 = plan.filter((n) => n.kind === 'note' && n.mark === '3')
  assert.equal(n3.length, 1)
  assert.match(n3[0].body, /^3 Becker, Opera, 204\.\n\n3 Becker，《著作集》，204。$/)
  assert.ok(!plan.some((n) => n.body === '3 Becker，《著作集》，204。')) // no Chinese-only Card is left
})

test('notes of one combined mark `$^{8,9}$` hang on the paragraph that carries it, not on a later one', () => {
  const src = ['# T', '', '# 题', '',
    'The data show aridity. $^{8,9}$ Irrigation was needed.', '', '数据显示干旱。$^{8,9}$ 需要灌溉。', '',
    'The rivers flood in spring. $^{10}$', '', '河流春季泛滥。$^{10}$', '',
    '$^{8}$ Wick, 673.', '', '$^{8}$ Wick，673。', '', '$^{9}$ Bar-Matthews, 166.', '', '$^{9}$ Bar-Matthews，166。', '',
    '$^{10}$ Kolars, 81.', '', '$^{10}$ Kolars，81。', ''].join('\n')
  const plan = buildPlan(parseSource(src), spec, {})
  const notes = plan.filter((n) => n.kind === 'note'), ps = plan.filter((n) => n.kind === 'p')
  assert.deepEqual(notes.map((n) => n.mark), ['8', '9', '10'])
  assert.deepEqual(notes.map((n) => n.parent), [ps[0].id, ps[0].id, ps[1].id])
})

test('a superscript after a unit is no note mark', () => {
  assert.equal(markRe('2').test('a small (6.74 m²), windowless room'), false)
  assert.equal(markRe('2').test('an area of 2 km² near the river'), false)
  assert.equal(markRe('2').test('labor structures.² Some workshops'), true)
  assert.equal(markRe('2').test('labor structures. $^{2}$ Some workshops'), true)
})

test('an HTML <sup> mark inside a table cell is a note mark', () => {
  assert.equal(markRe('116').test('<td>gnōstikaí<sup>116</sup></td>'), true)
  assert.equal(markRe('12').test('a<sup>11, 12</sup> b'), true)
  assert.equal(markRe('16').test('x<sup>116</sup>'), false)
})

test('bracketed note numbers under a notes heading; a Chinese block the parser left unpaired goes to its English notes by number', () => {
  const src = ['# T', '', '# 题', '',
    'Taxes rose.$^{1}$ Grain was shipped.$^{2}$', '', '赋税上升。$^{1}$ 粮食被运出。$^{2}$', '',
    '# Notes:', '', '# 注：', '',
    '(1) Morony 1984, 107.\n(2) $^{(2)}$ Gascou 1983.', '', '',
    '$^{(2)}$ Worp 2004.', '', '',
    '（1）Morony 1984，107。\n（2）Gascou 1983。', ''].join('\n')
  const plan = buildPlan(parseSource(src), { ...spec, notesHeading: 'Notes:' }, {})
  const notes = plan.filter((n) => n.kind === 'note')
  assert.deepEqual(notes.map((n) => n.mark), ['1', '2', '2'])
  assert.match(notes[0].body, /^\(1\) Morony 1984, 107\.\n\n（1）Morony 1984，107。$/)
  assert.ok(!plan.some((n) => n.kind === 'p' && /^（1）/.test(n.body))) // no Chinese-only Card is left
})

test('chapterHeader: a running header printed above each chapter title is the chain\'s first Card, not the title', () => {
  const src = ['# Shaping a State: The World', '', '# 塑造一个国家：世界', '', 'Petra M. Sijpesteijn', '', 'DOI:10.1093/x.003.0002', '',
    '# The Egyptian Context', '', '# 埃及的背景', '', 'Egypt lies on the Nile.', '', '埃及位于尼罗河畔。', ''].join('\n')
  const plan = buildPlan(parseSource(src), { ...spec, chapterHeader: 'Shaping a State: The World' }, {})
  const [c] = plan.filter((n) => n.kind === 'chapter')
  assert.equal(c.title, '第 1 章 埃及的背景')
  const head = plan.find((n) => n.kind === 'list' && /页眉/.test(n.title))
  assert.match(head.body, /^Shaping a State: The World {2}\n塑造一个国家：世界\n\nPetra M\. Sijpesteijn/)
  assert.equal(plan.findIndex((n) => n === head) < plan.findIndex((n) => n.kind === 'p'), true)
})

test('numberLine: a division number printed as a plain line above the title goes into the chapter Card', () => {
  const src = ['MORE-TO-KNOW IV', '', '# A Golden Age?', '', '# 黄金时代？', '', 'Isabel Toral', '',
    'The Tigris feeds the canals of the city, and the city grew along them for a century and more.', '', '底格里斯河为城中运河供水，城市沿运河生长了一个多世纪。', ''].join('\n')
  const plan = buildPlan(parseSource(src), { ...spec, authorLine: true, divisions: [{ key: 'm4', kind: 'chapter', n: 0, label: '拓展四', from: 1, to: 1e9, numberLine: true }] }, {})
  const [c] = plan.filter((n) => n.kind === 'chapter')
  assert.match(c.title, /黄金时代/)
  assert.match(c.body, /\*\*MORE-TO-KNOW IV\*\*/)
  assert.match(c.body, /Isabel Toral/)
  assert.equal(plan.filter((n) => n.kind === 'p').length, 1)
})

test('authorLines: exactly n paragraphs after the title form the author block (a subtitle, then the author)', () => {
  const src = ['CHAPTER 15', '', '# Prose Writing', '', '# 散文写作', '', 'An Overview', '', '概览', '', 'Isabel Toral', '', 'Isabel Toral（伊莎贝尔·托拉尔）', '',
    '## Introduction', '', '## 引言', '', 'Prose flourished in the city for three centuries.', '', '散文在城中繁荣了三个世纪。', ''].join('\n')
  const plan = buildPlan(parseSource(src), { ...spec, authorLine: true, divisions: [{ key: 'c15', kind: 'chapter', n: 15, from: 1, to: 1e9, authorLines: 2 }] }, {})
  const [c] = plan.filter((n) => n.kind === 'chapter')
  assert.match(c.body, /An Overview/)
  assert.match(c.body, /伊莎贝尔·托拉尔/)
  assert.equal(plan.filter((n) => n.kind === 'p').length, 1)
})

test('a heading printed twice in a row with the same text is one section, not two', () => {
  const src = ['# T', '', '# 题', '', '## 3.2.2 Nājid b. Muslim', '', '## 3.2.2 Nājid b. Muslim', '',
    'Nājid is named in twenty-seven letters edited here.', '', '本书所编校的二十七封书信中提到 Nājid。', ''].join('\n')
  const plan = buildPlan(parseSource(src), spec, {})
  const secs = plan.filter((n) => n.kind === 'section')
  assert.equal(secs.length, 1)
  assert.equal(plan.filter((n) => n.kind === 'p')[0].parent, secs[0].id)
})

test("a paper's endnotes under one NOTES heading hang on the marked paragraphs of several sections", () => {
  const src = ['## Introduction', '', '## 引言', '', 'First claim.$^{1}$', '', '第一个论点。$^{1}$', '',
    '## Method', '', '## 方法', '', 'Second claim.$^{2}$', '', '第二个论点。$^{2}$', '',
    '## NOTES', '', '## 注释', '', '1. Note one.', '', '1. 注一。', '', '2. Note two.', '', '2. 注二。', ''].join('\n')
  const lines = src.split('\n')
  const at = (s) => lines.indexOf(s) + 1
  const spec3 = { title: { en: 'P', zh: '文' }, titlePageEnd: 0, divisions: [
    { key: 's1', kind: 'back', from: 1, to: at('## Method') - 1, label: '§1' },
    { key: 's2', kind: 'back', from: at('## Method'), to: at('## NOTES') - 1, label: '§2' },
    { key: 'notes', kind: 'notes', from: at('## NOTES'), to: 1e9, label: '注释', sections: { NOTES: ['s1', 's2'] } }] }
  const ps = parseSource(src)
  const plan = buildPlan(ps, spec3, {})
  const paras = plan.filter((n) => n.kind === 'p' || n.kind === 'list') // short lines are a list Card
  const notes = plan.filter((n) => n.kind === 'note')
  assert.equal(notes.length, 2)
  assert.deepEqual(notes.map((n) => n.parent), paras.map((p) => p.id))
  assert.deepEqual(unplaced(ps, plan), [])
})
