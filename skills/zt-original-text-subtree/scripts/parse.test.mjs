// Owner: Xingtong Chen
import test from 'node:test'
import assert from 'node:assert/strict'
import { parseSource } from './parse.mjs'

test('notes the OCR glued under a paragraph split off, and pair with their glued translation by number', () => {
  const src = [
    'Text of the paragraph, the end of a quotation.',
    '$^{25}$ In late Antiquity, see Harper 2011.\\',
    '$^{26}$ Wickham 2021, 3–40.',
    '',
    '“段落的译文，引文的末尾。',
    '$^{25}$ 关于古典晚期，参见 Harper 2011。\\',
    '$^{26}$ Wickham 2021, 3–40。',
    '',
  ].join('\n')
  const pairs = parseSource(src)
  assert.deepEqual(pairs.map((p) => p.t), ['p', 'note', 'note'])
  assert.match(pairs[0].en, /^Text of the paragraph/)
  assert.match(pairs[0].zhText, /^“段落的译文/)
  assert.deepEqual(pairs.slice(1).map((p) => [p.mark, !!p.zhText]), [['25', true], ['26', true]])
})

test('a glued head printed as the bare previous note is a note', () => {
  const src = ['52 Quibusdam aliquam vacationem munerum.', '$^{53}$ CIL VII 49.', ''].join('\n')
  const pairs = parseSource(src)
  assert.deepEqual(pairs.map((p) => [p.t, p.mark]), [['note', '52'], ['note', '53']])
})

test('a Chinese note line in Latin letters is the twin of its English note', () => {
  const src = ['$^{57}$ Asterius Amas. Or. 3 (PG 40.209).', '', '$^{57}$ *Asterius Amas. Or.* 3 (PG 40.209)。', ''].join('\n')
  const pairs = parseSource(src)
  assert.equal(pairs.length, 1)
  assert.equal(pairs[0].mark, '57')
  assert.match(pairs[0].zhText, /。$/)
})

test('a paragraph glued after a run of notes is body text, and pairs with its glued translation', () => {
  const src = [
    '$^{30}$ Ammianus 22.10.6.\\',
    '$^{31}$ See Wiemer 1995a, 108–10.',
    'Afterward, the bitter allegations, $^{34}$ make it unlikely.',
    '',
    '$^{30}$ 阿米阿努斯 22.10.6。\\',
    '$^{31}$ 参见Wiemer 1995a，108–110。',
    '此后，尖锐指控，$^{34}$使得上层背书不太可能。',
    '',
  ].join('\n')
  const pairs = parseSource(src)
  assert.deepEqual(pairs.map((p) => [p.t, p.mark ?? null]), [['note', '30'], ['note', '31'], ['p', null]])
  assert.ok(pairs.every((p) => p.en && p.zhText))
  assert.doesNotMatch(pairs[1].en, /Afterward/)
})

test('page marks of the OCR pipeline are no blocks, and a paragraph cut by one still pairs', () => {
  const src = ['<!-- PDF page 3 -->', '', 'A paragraph of the source.', '', '源文的一段。', '', '<!-- PDF page 4 -->', '', 'Next paragraph.', '', '下一段。', ''].join('\n')
  const pairs = parseSource(src)
  assert.deepEqual(pairs.map((p) => p.t), ['p', 'p'])
  assert.ok(pairs.every((p) => !/PDF page/.test(`${p.en}${p.zhText}`)))
})
