// node --test dialogue.test.mjs
import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { createZt } from './zt.mjs'
import { termTargets, linkTargets, section, headTerms, estimateTerms, otherSide, judgedKeys, unjudged, judgedFile, statementKey, termSyncEquivs, surveyId, widen, pairsFor, messages, withCorrespondence, linksFromAnswers, termSyncStats, runDialogue } from './dialogue.mjs'

const aHead = 'A/2|a'
const aSecond = 'A/3|a'
const bHead = 'B/2|a'
const aEstimate = aHead + '|a'
const bEstimate = bHead + '|a'

function workDir(t) {
  const out = fs.mkdtempSync(path.join(os.tmpdir(), 'zt-dialogue-test-'))
  t.after(() => fs.rmSync(out, { recursive: true, force: true }))
  return out
}

function mockArchive() {
  const trees = ['A', 'B', 'C'].map((tree) => ({ tree, kind: 'literature' }))
  const models = new Map([aHead, aSecond, bHead].map((address) => [address, {
    head: { address, title: '模型', body: '**问题**\n估计什么' },
    level: 'empirical',
    build: { order: [{ address: address + '|a', role: 'estimate' }, { address: 'A/99', role: 'estimate', line: 'shared' }] },
  }]))
  const records = new Map()
  function put(address, body, type = 'model') {
    const title = '卡片 ' + address
    const text = '# ' + title + '\r\n\r\n' + body + '\r\n'
    records.set(address, { address, title, body, text, type, card_id: address, workspace: 'agent', statement_fingerprint: address })
  }
  for (const at of models.keys()) put(at + '|a', '估计 [[规模@' + at[0] + '/9]]')
  for (const tree of ['A', 'B']) {
    put(tree + '/5', '发现 [[规模@' + tree + '/9]]', 'finding')
    put(tree + '/9', '等义术语：[[' + (tree === 'A' ? 'B' : 'A') + '/9]]', 'term')
    records.get(tree + '/9').links = linkTargets(records.get(tree + '/9').body)
  }
  const calls = []
  const archive = { models, records, calls, put, revision: 10 }
  const view = () => ({ archive_revision: archive.revision, archive_identity: { archive_id: 'fixture' } })
  const treeRows = (tree) => {
    const cards = [{ address: tree, type: 'literature' }]
    for (const [address, model] of models) {
      if (!address.startsWith(tree + '/')) continue
      cards.push({ address, type: 'model', level: model.level })
      cards.push({ address: address + '|a', type: 'model', level: null, facet: 'estimate', head: address })
    }
    if (records.has(tree + '/5')) cards.push({ address: tree + '/5', type: 'finding' })
    return cards
  }
  archive.client = createZt((batch, options) => {
    calls.push(...batch)
    const output = []
    for (const [i, { tool, arguments: args }] of batch.entries()) {
      const override = archive.override?.(tool, args)
      if (override?.code) {
        output.push(i + ' error ' + override.error, 'refusal ' + JSON.stringify(override))
        break
      }
      let reply = override
      if (!reply && tool === 'list_trees') reply = { trees }
      if (!reply && tool === 'export_titles') {
        assert.deepEqual(args, { zone: 'literature' })
        const titles = trees.flatMap(({ tree }) => treeRows(tree).map(({ head, ...row }) => ({
          ...row, tree, workspace: tree === 'B' ? 'human' : 'agent',
        })))
        // One old Model row is enough to require the legacy discovery path.
        if (archive.omitTitleLevel) delete titles.find((row) => row.address === bHead).level
        reply = { titles, count: titles.length, complete: true, ...view() }
      }
      if (!reply && tool === 'get_tree') {
        reply = { tree: args.tree, cards: treeRows(args.tree), complete: true, ...view() }
      }
      if (!reply && tool === 'get_tree_models') {
        assert.equal(args.expected_archive_revision, archive.revision)
        const addresses = args.heads || [...models.keys()].filter((at) => at.startsWith(args.tree + '/'))
        reply = { models: addresses.map((at) => models.get(at)), missing: [], complete: true, count: addresses.length, ...view() }
      }
      if (!reply && tool === 'get_cards') {
        const cards = args.addresses.filter((at) => records.has(at)).map((at) => records.get(at))
        const missing = args.addresses.filter((at) => !records.has(at))
        reply = { cards, missing, complete: !missing.length, ...view() }
      }
      if (!reply && tool === 'get_card') reply = records.get(args.at)
      if (!reply && tool === 'edit_card') {
        assert.deepEqual(options.allow, [args.at])
        const live = records.get(args.at)
        if (archive.beforeEdit) archive.beforeEdit(args, live)
        if (args.base !== live.text) {
          const message = 'card ' + args.at + ' changed since it was opened; reload it and try again'
          output.push(i + ' error ' + message, message + ' ' + JSON.stringify({ error: message }))
          break
        }
        if (!archive.discardWrite) {
          records.set(args.at, { ...live, body: args.body, text: '# ' + live.title + '\n\n' + args.body })
          // zt refreshes the stored Reverse links of a target as part of a forward edit.
          const target = records.get(args.at === aEstimate ? bEstimate : aEstimate)
          target.text += '\n<!-- zt:reverse-links -->\n[[' + args.at + ']]'
          archive.revision++
        }
        output.push(i + ' ok ' + args.at)
        continue
      }
      assert.ok(reply, 'unexpected call ' + tool)
      output.push(i + ' ' + JSON.stringify(reply))
    }
    return output.join('\n')
  })
  return archive
}

test('batch and book survey use one Literature title export and preserve positional survey artifacts', (t) => {
  const work = workDir(t)
  const { client, calls } = mockArchive()
  const options = { client, judgedPath: path.join(work, 'judged.jsonl') }
  const batch = runDialogue(['survey', '--heads', [aHead, aSecond, bHead].join(','), '--out', work, '--json'], options)
  assert.deepEqual(batch.surveys.map((row) => row.head), [aHead, aSecond, bHead])
  assert.equal(batch.surveys[0].out, path.join(work, 'A__2_a'))
  assert.equal(calls.filter((c) => c.tool === 'export_titles').length, 1)
  assert.equal(calls.filter((c) => c.tool === 'list_trees' || c.tool === 'get_tree').length, 0)
  assert.deepEqual(calls.filter((c) => c.tool === 'get_tree_models').map((c) => c.arguments.tree), ['A', 'B'])
  const fetched = calls.filter((c) => c.tool === 'get_cards').flatMap((c) => c.arguments.addresses)
  assert.equal(fetched.length, new Set(fetched).size)
  assert.ok(fetched.includes('A/9') && fetched.includes('B/9'))
  assert.equal(calls.some((c) => ['get_model', 'get_card'].includes(c.tool)), false)

  for (const { head, out, pairs_file, survey_id, messages, ...summary } of batch.surveys) {
    const singleOut = path.join(work, 'single-' + head.replace(/[^A-Za-z0-9]/g, '-'))
    const single = runDialogue(['survey', head, '--out', singleOut], options)
    assert.deepEqual(single, { head, survey_id, ...summary, messages: single.messages })
    const pairs = JSON.parse(fs.readFileSync(pairs_file, 'utf8')).pairs
    assert.ok(pairs.length)
    if (head === aHead) assert.deepEqual(pairs.map((p) => p.to), [aSecond + '|a', bEstimate, 'B/5'])
    assert.equal(fs.readFileSync(pairs_file, 'utf8'), fs.readFileSync(path.join(singleOut, 'pairs.json'), 'utf8'))
    assert.equal(messages.length, single.messages.length)
    for (const file of fs.readdirSync(out).filter((name) => name.startsWith('judge-'))) {
      assert.deepEqual(fs.readFileSync(path.join(out, file)), fs.readFileSync(path.join(singleOut, file)))
    }
  }

  calls.length = 0
  const book = runDialogue(['survey', '--book', 'A', '--out', path.join(work, 'book')], options)
  assert.deepEqual(book.surveys.map((row) => row.survey_id), batch.surveys.slice(0, 2).map((row) => row.survey_id))
  assert.deepEqual(calls.filter((c) => c.tool === 'get_tree_models' && c.arguments.tree === 'A')
    .map((c) => c.arguments.heads), [undefined])
})

test('a title export missing one Model level falls back with identical pairs, survey IDs and messages', (t) => {
  const root = workDir(t)
  const archive = mockArchive()
  const options = { client: archive.client, judgedPath: path.join(root, 'judged.jsonl') }
  for (const selection of [['--heads', [bHead, aHead, aSecond].join(',')], ['--book', 'A']]) {
    archive.omitTitleLevel = false
    const fast = runDialogue(['survey', ...selection, '--out', path.join(root, 'fast')], options)
    archive.calls.length = 0
    archive.omitTitleLevel = true
    const legacy = runDialogue(['survey', ...selection, '--out', path.join(root, 'legacy')], options)
    assert.equal(archive.calls.filter((c) => c.tool === 'export_titles').length, 1)
    assert.equal(archive.calls.filter((c) => c.tool === 'list_trees').length, 1)
    assert.deepEqual(archive.calls.filter((c) => c.tool === 'get_tree').map((c) => c.arguments.tree), ['A', 'B', 'C'])
    assert.deepEqual(legacy.surveys.map((s) => s.head), fast.surveys.map((s) => s.head))
    for (const [i, actual] of legacy.surveys.entries()) {
      const expected = fast.surveys[i]
      assert.equal(actual.survey_id, expected.survey_id)
      assert.deepEqual(fs.readFileSync(actual.pairs_file), fs.readFileSync(expected.pairs_file))
      assert.deepEqual(actual.messages.map((file) => fs.readFileSync(file)),
        expected.messages.map((file) => fs.readFileSync(file)))
    }
  }
})

test('an interrupted revision scan is discarded and retried as one fresh view', (t) => {
  const out = workDir(t)
  const archive = mockArchive()
  let drifted = false
  archive.override = (tool, args) => {
    if (tool === 'get_tree_models' && !drifted) {
      drifted = true
      archive.revision++
      return { code: 'revision_drift', error: 'changing view', archive_revision: archive.revision }
    }
    if (tool === 'export_titles') {
      assert.equal(fs.existsSync(path.join(out, 'pairs.json')), false)
    }
  }
  const r = runDialogue(['survey', aHead, '--out', out], { client: archive.client, judgedPath: path.join(out, 'judged.jsonl') })
  assert.equal(r.pairs, 3)
  assert.equal(archive.calls.filter((c) => c.tool === 'export_titles').length, 2)
  assert.deepEqual(archive.calls.filter((c) => c.tool === 'get_tree_models' && c.arguments.tree === 'A')
    .map((c) => c.arguments.expected_archive_revision), [10, 11])
})

test('survey rejects a title export whose count differs from the returned rows', (t) => {
  const out = workDir(t)
  const archive = mockArchive()
  archive.override = (tool) => {
    if (tool === 'export_titles') return { titles: [], count: 1, complete: true, archive_revision: archive.revision }
  }
  const options = { client: archive.client, judgedPath: path.join(out, 'judged.jsonl') }
  assert.throws(() => runDialogue(['survey', aHead, '--out', out], options), /export_titles returned an incomplete/)
  assert.equal(archive.calls.some((c) => ['list_trees', 'get_tree', 'get_tree_models'].includes(c.tool)), false)
  assert.equal(fs.existsSync(path.join(out, 'pairs.json')), false)
})

function stageApply(t, kind = 'estimate', {
  from = aEstimate, to = kind === 'estimate' ? bEstimate : 'B/5', verdictKind = '印证',
} = {}) {
  const out = workDir(t)
  const answers = path.join(out, 'answers.jsonl')
  const judgedPath = path.join(out, 'judged.jsonl')
  const archive = mockArchive()
  for (const at of [from, to]) {
    if (!archive.records.has(at)) archive.put(at, '估计 ' + at)
  }
  const pair = {
    id: 'p1', from, to, kind,
    from_sk: statementKey(archive.records.get(from).body),
    to_sk: statementKey(archive.records.get(to).body),
  }
  fs.writeFileSync(path.join(out, 'pairs.json'), JSON.stringify({ head: aHead, pairs: [pair] }))
  fs.writeFileSync(answers, JSON.stringify({ pair: 'p1', same: true, kind: verdictKind, reason: '测试判断' }) + '\n')
  return { out, judgedPath, archive, to, apply: () => runDialogue(['apply', aHead, '--out', out, '--answers', answers],
    { client: archive.client, judgedPath }) }
}

test('apply writes each carrier once using exact raw text, including a fresh reverse-link base, then records the verified verdict', (t) => {
  const staged = stageApply(t)
  const { archive, judgedPath } = staged
  const bases = []
  archive.beforeEdit = (_args, live) => bases.push(live.text)
  archive.override = (tool, args) => {
    if (tool === 'get_cards' && args.addresses?.length) {
      assert.equal(fs.existsSync(judgedPath), false)
      assert.deepEqual(args.addresses, [aEstimate, bEstimate])
    }
  }
  const result = staged.apply()
  assert.equal(result.ok, true)
  const edits = archive.calls.filter((c) => c.tool === 'edit_card').map((c) => c.arguments)
  assert.deepEqual(edits.map((a) => a.at), [aEstimate, bEstimate])
  assert.deepEqual(edits.map((a) => a.base), bases)
  assert.match(edits[0].base, /\r\n/)
  assert.match(edits[1].base, /zt:reverse-links/)
  assert.match(archive.records.get(bEstimate).body, /印证 \[\[A\/2\|a\|a\]\]/)
  assert.equal(JSON.parse(fs.readFileSync(judgedPath, 'utf8')).same, true)
})

test('stale base names the refused carrier and never records the partially written positive pair', (t) => {
  const staged = stageApply(t)
  const { archive, judgedPath, out } = staged
  archive.beforeEdit = ({ at }, live) => {
    if (at !== bEstimate) return
    live.text += '\n[[B/6]]'
  }
  const result = staged.apply()
  assert.equal(result.ok, false)
  assert.equal(result.errors, 1)
  assert.equal(result.written, 1)
  assert.deepEqual(result.failedAt, [bEstimate])
  assert.equal(result.failures[0].ok, false)
  assert.match(result.failures[0].error.error, /changed since it was opened/)
  assert.equal(fs.existsSync(judgedPath), false)

  const surveyOut = path.join(out, 'recovery')
  const recoverable = () => {
    runDialogue(['survey', aHead, '--out', surveyOut], { client: archive.client, judgedPath })
    return JSON.parse(fs.readFileSync(path.join(surveyOut, 'pairs.json'), 'utf8')).pairs.some((p) => p.to === bEstimate)
  }
  assert.equal(recoverable(), true)
  archive.beforeEdit = null
  const retry = staged.apply()
  assert.equal(retry.ok, true)
  assert.equal(retry.written, 1)
  assert.match(archive.records.get(bEstimate).body, /印证 \[\[A\/2\|a\|a\]\]/)
  assert.equal(JSON.parse(fs.readFileSync(judgedPath, 'utf8')).same, true)
  fs.rmSync(judgedPath)
  assert.equal(recoverable(), false)
})

test('a half-written retry refuses an opposing correspondence in either direction', (t) => {
  for (const [at, target] of [['A/1', 'B/1'], ['B/1', 'A/1']]) {
    const staged = stageApply(t, 'estimate', { from: 'A/1', to: 'B/1', verdictKind: '反驳' })
    const { archive, judgedPath } = staged
    const card = archive.records.get(at)
    card.body += `\n**对应**\n印证 [[${target}]]：old。`
    const body = card.body
    card.text = '# ' + card.title + '\n\n' + body

    const result = staged.apply()
    assert.equal(result.ok, false)
    assert.deepEqual(result.failedAt, [at])
    assert.deepEqual(result.unverified, ['p1'])
    assert.equal(result.failures[0].error.code, 'conflicting_correspondence')
    assert.equal(archive.calls.some((call) => call.tool === 'edit_card'), false)
    assert.equal(archive.records.get(at).body, body)
    assert.equal(fs.existsSync(judgedPath), false)
  }
})

test('apply withholds judgment if either direction persists with the wrong relation kind', (t) => {
  for (const at of [aEstimate, bEstimate]) {
    const staged = stageApply(t)
    const { archive, judgedPath } = staged
    archive.beforeEdit = (args) => {
      if (args.at !== bEstimate) return
      if (at === bEstimate) args.body = args.body.replace('印证', '对照')
      else {
        const forward = archive.records.get(aEstimate)
        forward.body = forward.body.replace('印证', '对照')
        forward.text = forward.text.replace('印证', '对照')
      }
    }

    const result = staged.apply()
    assert.equal(result.written, 2)
    assert.equal(result.ok, false)
    assert.deepEqual(result.unverified, ['p1'])
    const target = at === aEstimate ? bEstimate : aEstimate
    assert.ok(archive.records.get(at).body.includes(`对照 [[${target}]]`))
    assert.equal(fs.existsSync(judgedPath), false)
  }
})

test('apply refuses a Finding that changed before the write and withholds judgment if it changes during the write', (t) => {
  for (const when of ['before apply', 'before edit', 'during edit']) {
    const staged = stageApply(t, 'finding')
    const { archive, judgedPath, to } = staged
    const changeFinding = () => {
      const finding = archive.records.get(to)
      finding.body += '\n**量级**：9'
      finding.text += '\n**量级**：9'
      archive.revision++
    }
    if (when === 'during edit') archive.beforeEdit = changeFinding
    else if (when === 'before edit') {
      let endpointReads = 0
      archive.override = (tool, args) => {
        if (tool === 'get_cards' && args.addresses.includes(to) && ++endpointReads === 2) changeFinding()
      }
    } else changeFinding()
    const result = staged.apply()
    assert.equal(result.ok, false)
    assert.deepEqual(result.unverified, ['p1'])
    assert.match(result.verification_error, /B\/5.*run a new survey/)
    assert.equal(archive.calls.filter((c) => c.tool === 'edit_card').length, Number(when === 'during edit'), when)
    assert.equal(fs.existsSync(judgedPath), false)
  }
})

test('apply refuses a target whose workspace changed since the survey', (t) => {
  const staged = stageApply(t)
  const { archive, out, to } = staged
  const pairsFile = path.join(out, 'pairs.json')
  const survey = JSON.parse(fs.readFileSync(pairsFile, 'utf8'))
  survey.pairs[0].to_workspace = 'human'
  fs.writeFileSync(pairsFile, JSON.stringify(survey))
  assert.equal(archive.records.get(to).workspace, 'agent')

  const result = staged.apply()
  assert.equal(result.ok, false)
  assert.equal(result.failures[0].error.code, 'stale_statement')
  assert.equal(result.failures[0].at, to)
  assert.equal(result.written, 0)
  assert.equal(archive.calls.some((call) => call.tool === 'edit_card'), false)
})

test('apply requires a raw base and persisted correspondence even when the write reports success', (t) => {
  const missing = stageApply(t, 'finding')
  delete missing.archive.records.get(aEstimate).text
  const refused = missing.apply()
  assert.deepEqual(refused.failedAt, [aEstimate])
  assert.equal(missing.archive.calls.some((c) => c.tool === 'edit_card'), false)
  assert.equal(fs.existsSync(missing.judgedPath), false)

  const lost = stageApply(t, 'finding')
  lost.archive.discardWrite = true
  lost.archive.records.get(aEstimate).body += '\n来源：[[B/5]]'
  const result = lost.apply()
  assert.equal(result.written, 1)
  assert.equal(result.ok, false)
  assert.deepEqual(result.unverified, ['p1'])
  assert.equal(fs.existsSync(lost.judgedPath), false)
})

test('survey, withCorrespondence and check agree on authored correspondence section boundaries', (t) => {
  const out = workDir(t)
  const { client, records } = mockArchive()
  const options = { client, judgedPath: path.join(out, 'judged.jsonl') }
  const link = '印证 [[B/5]]：方向一致。'
  const pair = { id: 'p1', from: aEstimate, to: 'B/5', kind: 'finding' }
  fs.writeFileSync(path.join(out, 'pairs.json'), JSON.stringify({ head: aHead, pairs: [pair] }))
  fs.writeFileSync(path.join(out, 'applied.json'), JSON.stringify({
    head: aHead, links: [{ ...pair, line: link }], written: [aEstimate], errors: [], unverified: [],
  }))
  const cases = [
    ['**对应**：' + link, true],
    ['对应：' + link, true],
    ['**对应**：\r\n\r\n' + link, true],
    ['**对应**\n\n**量级**：' + link, false, true],
    ['**对应**\n## 量级\n' + link, false, true],
    ['**对应**\n出处：' + link, false, true],
    ['**对应**\n<!-- zt:reverse-links -->\n' + link, false],
    ['普通引用 [[B/5]]\n**对应**\n[[规模@B/5]]', false, true],
  ]
  for (const [body, existing, ordinary] of cases) {
    fs.writeFileSync(options.judgedPath, '')
    const card = records.get(aEstimate)
    card.body = '估计 [[规模@A/9]]\n' + body
    const edited = withCorrespondence(card.body, 'B/5', link)
    assert.equal(edited === null, existing, body)
    const report = runDialogue(['check', aHead, '--out', out], options)
    assert.equal(report.missing_links, existing ? 0 : 1, body)
    assert.equal(report.proposed_again, existing || ordinary ? 0 : 1, body)
    assert.equal(report.unjudged, 1, body)
    assert.equal(report.ok, false, body)
    fs.writeFileSync(options.judgedPath, JSON.stringify({ from: pair.from, to: pair.to, same: true }) + '\n')
    if (edited !== null) card.body = edited
    assert.equal(runDialogue(['check', aHead, '--out', out], options).ok, true, body)
  }
})

test('single and batched zero-link checks require the apply record and every persisted judgment without archive reads', (t) => {
  const root = workDir(t)
  const out = path.join(root, 'A__2_a')
  fs.mkdirSync(out)
  const archive = mockArchive()
  const options = { client: archive.client, judgedPath: path.join(root, 'judged-test.jsonl') }
  const pair = { id: 'p1', from: aEstimate, to: 'B/5', kind: 'finding' }
  const record = { head: aHead, links: [], written: [], errors: [], unverified: [] }
  const pairsFile = path.join(out, 'pairs.json')
  const appliedFile = path.join(out, 'applied.json')
  fs.writeFileSync(pairsFile, JSON.stringify({ head: aHead, pairs: [pair] }))
  const negative = JSON.stringify({ from: pair.from, to: pair.to, same: false }) + '\n'
  for (const [label, applied, judgment] of [
    ['clean', record, negative],
    ['missing applied record', null, negative],
    ['corrupt applied record', '{', negative],
    ['apply errors', { ...record, errors: [{ error: 'write failed' }] }, negative],
    ['unverified write', { ...record, unverified: ['p1'] }, negative],
    ['verification error', { ...record, verification_error: 'drift' }, negative],
    ['written without links', { ...record, written: [aEstimate] }, negative],
    ['missing judgment', record, ''],
  ]) {
    if (applied === null) fs.rmSync(appliedFile, { force: true })
    else fs.writeFileSync(appliedFile, typeof applied === 'string' ? applied : JSON.stringify(applied))
    fs.writeFileSync(options.judgedPath, judgment)
    const single = runDialogue(['check', aHead, '--out', out], options)
    const batch = runDialogue(['check', '--heads', aHead, '--out', root, '--json'], options)
    assert.equal(single.ok, label === 'clean', label)
    assert.deepEqual(batch, { checks: [single], ok: single.ok }, label)
    if (applied === record) assert.deepEqual(single, {
      head: aHead, broken: 0, missing_links: 0, proposed_again: 0, unjudged: Number(!judgment), ok: Boolean(judgment),
    })
    else assert.ok(single.error, label)
    if (label === 'written without links') assert.match(single.error, /written cards without links/)
    assert.equal(archive.calls.length, 0, label)
    assert.equal(fs.existsSync(path.join(out, 'second')), false, label)
  }
  fs.rmSync(pairsFile)
  const missing = runDialogue(['check', '--heads', aHead, '--out', root], options)
  assert.equal(missing.ok, false)
  assert.match(missing.checks[0].error, /pairs\.json/)
  assert.equal(archive.calls.length, 0)
})

test('single-head check requires the original survey when an apply receipt exists', (t) => {
  const out = workDir(t)
  const archive = mockArchive()
  const options = { client: archive.client, judgedPath: path.join(out, 'judged.jsonl') }
  fs.writeFileSync(path.join(out, 'applied.json'), JSON.stringify({
    head: aHead, links: [], written: [], errors: [{ error: 'write failed' }], unverified: [],
  }))
  const args = ['check', aHead, '--out', out]
  const missing = runDialogue(args, options)
  assert.equal(missing.ok, false)
  assert.match(missing.error, /pairs\.json/)
  fs.writeFileSync(path.join(out, 'pairs.json'), JSON.stringify({ head: aHead, pairs: [] }))
  const empty = runDialogue(args, options)
  assert.equal(empty.ok, false)
  assert.match(empty.error, /applied\.json/)
  assert.equal(archive.calls.length, 0)
})

test('check rejects reversed or conflicting correspondence kinds on either carrier', (t) => {
  const staged = stageApply(t)
  const { archive, out, judgedPath } = staged
  const options = { client: archive.client, judgedPath }
  const args = ['check', aHead, '--out', out]
  assert.equal(staged.apply().ok, true)
  assert.equal(runDialogue(args, options).ok, true)
  for (const [at, target] of [[aEstimate, bEstimate], [bEstimate, aEstimate]]) {
    const card = archive.records.get(at)
    const original = card.body
    for (const body of [original.replace('印证 [[', '反驳 [['), `${original}\n反驳 [[${target}]]：方向相反。`]) {
      card.body = body
      assert.deepEqual(runDialogue(args, options), {
        head: aHead, broken: 0, missing_links: 1, proposed_again: 0, unjudged: 0, ok: false,
      })
    }
    card.body = original
  }
})

test('mixed batch checks both positive heads in one revision and writes second surveys after the fence', (t) => {
  const root = workDir(t)
  const archive = mockArchive()
  const judgedPath = path.join(root, 'judged-test.jsonl')
  const line = (at) => `印证 [[${at}]]：方向一致。`
  for (const [from, to] of [[aEstimate, bEstimate], [bEstimate, aEstimate]]) {
    const card = archive.records.get(from)
    card.body = withCorrespondence(card.body, to, line(to))
  }
  const zero = { head: aSecond, slug: 'A__3_a', from: aSecond + '|a', to: 'B/5' }
  const positive = [{ head: bHead, slug: 'B__2_a', from: bEstimate, to: aEstimate },
    { head: aHead, slug: 'A__2_a', from: aEstimate, to: bEstimate }]
  for (const entry of [zero, ...positive]) {
    const { head, slug, from, to } = entry
    const out = path.join(root, slug)
    const same = entry !== zero
    const pair = { id: 'p1', from, to, kind: same ? 'estimate' : 'finding' }
    fs.mkdirSync(out)
    fs.writeFileSync(path.join(out, 'pairs.json'), JSON.stringify({ head, pairs: [pair] }))
    fs.writeFileSync(path.join(out, 'applied.json'), JSON.stringify({
      head, links: same ? [{ ...pair, line: line(to), back: line(from) }] : [],
      written: same ? [from, to] : [], errors: [], unverified: [],
    }))
    fs.appendFileSync(judgedPath, JSON.stringify({ from, to, same }) + '\n')
  }
  const secondExists = ({ slug }) => fs.existsSync(path.join(root, slug, 'second', 'pairs.json'))
  let revisions = 0
  const client = { withRevision(callback) {
    revisions++
    return archive.client.withRevision((view) => {
      const corpus = callback(view)
      assert.equal(positive.some(secondExists), false)
      return corpus
    })
  } }
  const heads = [bHead, aSecond, aHead]
  const { checks, ok } = runDialogue(['check', '--heads', heads.join(','), '--out', root, '--json'], { client, judgedPath })
  assert.equal(ok, true)
  assert.deepEqual(checks, heads.map((head) => ({ head, broken: 0, missing_links: 0, proposed_again: 0, unjudged: 0, ok: true })))
  assert.equal(revisions, 1)
  assert.equal(archive.calls.filter((c) => c.tool === 'export_titles').length, 1)
  assert.deepEqual(archive.calls[1], { tool: 'get_cards', arguments: { addresses: [bEstimate, aEstimate], view: 'text' } })
  assert.equal(positive.every(secondExists), true)
  assert.equal(secondExists(zero), false)
})

test('ordinary authored citations exclude a pair in either direction with the baseline survey ID', (t) => {
  const out = workDir(t)
  // Pair lists and IDs from 4fdaf34c for these two citation directions.
  for (const [from, to, surveyId] of [
    [aEstimate, 'B/5', '81cb48ba9408b7bd'],
    ['B/5', aEstimate, 'ff1e5a24f2a4b52d'],
  ]) {
    const { client, records } = mockArchive()
    records.get(from).body += `\n普通引用 [[${to}]]。`
    const report = runDialogue(['survey', aHead, '--out', out], { client, judgedPath: path.join(out, 'judged.jsonl') })
    const { pairs } = JSON.parse(fs.readFileSync(path.join(out, 'pairs.json'), 'utf8'))
    assert.deepEqual(pairs.map((p) => [p.id, p.from, p.to]), [
      ['p1', aEstimate, aSecond + '|a'],
      ['p2', aEstimate, bEstimate],
    ])
    assert.equal(report.survey_id, surveyId)
  }
})

test('bulk text reads start at 200, shrink bounded replies and keep missing slots in request order', () => {
  const addresses = Array.from({ length: 201 }, (_, i) => 'A/' + i)
  const sizes = []
  const client = createZt((calls) => {
    const lines = []
    for (const [i, call] of calls.entries()) {
      const chunk = call.arguments.addresses
      sizes.push(chunk.length)
      assert.equal(call.arguments.view, 'text')
      if (chunk.length === 200) {
        lines.push(i + ' error reply exceeds limit', 'refusal {"code":"read_limit","limit_kind":"reply_bytes"}')
        break
      }
      const missing = chunk.filter((at) => at === addresses[3])
      const cards = chunk.filter((at) => !missing.includes(at)).map((address) => ({ address }))
      lines.push(i + ' ' + JSON.stringify({ cards, missing, complete: !missing.length }))
    }
    return lines.join('\n')
  })
  const cards = client.cards(addresses)
  assert.deepEqual(sizes, [200, 100, 100, 1])
  assert.deepEqual(cards.map((c) => c?.address ?? null), addresses.map((at, i) => i === 3 ? null : at))
})

test('the transport rejects silent omissions and reports failed and unattempted writes separately', () => {
  const reads = [{ tool: 'get_card', arguments: { at: aEstimate } }, { tool: 'get_card', arguments: { at: bEstimate } }]
  assert.throws(() => createZt(() => '0 {}').reads(reads), /1 results for 2 calls/)
  assert.throws(() => createZt(() => '1 {}').reads(reads), /out of sequence/)
  assert.throws(() => createZt(() => '0 {"cards":[],"missing":[],"complete":true}').cards([aEstimate]), /misaligned/)

  const calls = [aEstimate, bEstimate, 'C/1'].map((at) => ({ tool: 'edit_card', arguments: { at, base: 'raw' } }))
  const response = '0 ok ' + aEstimate + '\n1 error card_locked: owner lock\ncard_locked {"error":"card_locked","tree":"B"}\nresume: -From 1'
  assert.deepEqual(createZt(() => response).writes(calls), [
    { at: aEstimate, ok: true, error: null, address: aEstimate },
    { at: bEstimate, ok: false, error: { message: 'card_locked: owner lock', error: 'card_locked', tree: 'B' } },
    { at: 'C/1', ok: false, error: { code: 'not_run', message: 'an earlier write failed' } },
  ])
})

test('writes require a successful acknowledgment for the requested address', () => {
  const calls = [{ tool: 'edit_card', arguments: { at: aEstimate } }]
  for (const payload of ['{}', 'ok ' + bEstimate, JSON.stringify({ address: aEstimate, error: 'refused' }),
    JSON.stringify({ address: aEstimate, isError: true })]) {
    assert.equal(createZt(() => '0 ' + payload).writes(calls)[0].ok, false, payload)
  }
  assert.equal(createZt(() => '0 ' + JSON.stringify({ address: aEstimate })).writes(calls)[0].ok, true)
})

test('writes reject negative acknowledgments even for the requested address', () => {
  const calls = [{ tool: 'edit_card', arguments: { at: 'A/1' } }]
  for (const payload of ['{"address":"A/1","ok":false}', '{"address":"A/1","applied":false}']) {
    assert.deepEqual(createZt(() => '0 ' + payload).writes(calls), [
      { at: 'A/1', ok: false, error: { code: 'unconfirmed_write', message: 'no confirmed write for A/1' } },
    ])
  }
})

test('indexed JSON payloads preserve literal Unicode line and paragraph separators', () => {
  const card = { address: aEstimate, body: '前\u2028中\u2029后' }
  const calls = [{ tool: 'get_card', arguments: { at: aEstimate } }]
  assert.deepEqual(createZt(() => '0 ' + JSON.stringify(card)).reads(calls), [card])
})


test('Term links and plain Links are read apart', () => {
  const text = '社交技能[[社交技能@A/1|c|3]]与企业规模[[企业规模@A/1|c|9]]，见 [[A/5|c]]。'
  assert.deepEqual(termTargets(text), ['A/1|c|3', 'A/1|c|9'])
  assert.deepEqual(linkTargets(text), ['A/5|c'])
})

test('the estimand section is read up to the next label', () => {
  assert.equal(section('**问题**\n问。\n\n**估计对象**\n规模对社交技能要求的关联。\n\n**设计**\ncross-section：比较。', '估计对象'), '规模对社交技能要求的关联。')
  assert.equal(section('没有这一节。', '估计对象'), '')
})

test('a label written inline (问题：…) is read from the text after its colon', () => {
  // bergin2026exchange/6|a and goldsmithpinkham2020bartik/8|a open with `问题：…` on the label's own line.
  const body = '问题：[[资本管制@B/1|a|b]]是否提高生产率。\n数据是面板。\n\n**结构**\n- 数据 [[B/6|a|a]]'
  assert.equal(section(body, '问题'), '[[资本管制@B/1|a|b]]是否提高生产率。\n数据是面板。')
  assert.equal(section('**问题**：哪些因素。\n\n**设计**\n比较。', '问题'), '哪些因素。')
  assert.deepEqual(headTerms({ title: 't', body }), ['B/1|a|b'])
  assert.equal(section('对问题：无关。', '问题'), '')
})

test('the estimand Terms are the head title, **问题** and **估计对象**, since a Term is linked only where a Card first names it', () => {
  // ebrill2001modern/5|a: 增值税 is linked in **问题**, so **估计对象** names it as plain text. A Term the head links
  // in a later section (a regressor in **设计** or **主要估计**) is not the estimand: an estimate that names it
  // pairs on it as its own.
  const body = [
    '**问题**', '哪些因素决定[[增值税@E/23|a]]的收入。', '',
    '**估计对象**', '税率与增值税收入之比的弹性。', '',
    '**设计**', 'cross-section：比较[[开放度@E/24|c]]不同的国家。', '',
    '来源：[[E]] §4',
  ].join('\n')
  assert.deepEqual(headTerms({ title: '增值税收入的决定因素', body }), ['E/23|a'])
  assert.deepEqual(headTerms({ title: 't', body: '**估计对象**\n无术语。' }), [])
})

test('a pair needs a shared Term (or its zt-term-sync equivalent) and no Link either way', () => {
  const head = new Set()
  const ours = [{ address: 'A/5|c|a|3|a', title: '估计：规模', body: '**对应**\n对照 [[C/2|a|3|a]]：已经比较。', ...estimateTerms('规模', head, widen(['A/1|c|3'], new Map([['A/1|c|3', ['B/1|c|7']]]))) }]
  const theirs = [
    { address: 'B/4|b|a|3|a', title: '估计：社交', body: '社交[[社交@B/1|c|7]]', kind: 'estimate', own: new Set(['B/1|c|7']), head: new Set() },
    { address: 'C/2|a|3|a', title: '估计：已链', body: '社交[[社交@B/1|c|7]]', kind: 'estimate', own: new Set(['B/1|c|7']), head: new Set() },
    { address: 'D/3|c|a', title: '发现：无关', body: '价格[[价格@D/1|c|1]]', kind: 'finding', own: new Set(['D/1|c|1']), head: new Set() },
  ]
  const pairs = pairsFor(ours, theirs)
  assert.deepEqual(pairs.map((p) => [p.id, p.from, p.to, p.shared]), [['p1', 'A/5|c|a|3|a', 'B/4|b|a|3|a', ['B/1|c|7']]])
})

test('pairs record the target workspace when known without changing the survey ID', () => {
  const terms = new Set(['A/9'])
  const ours = [{ address: aEstimate, body: '估计 [[规模@A/9]]', terms, specific: true, workspace: 'agent' }]
  const target = { address: bEstimate, body: '估计 [[规模@A/9]]', kind: 'estimate', own: terms, head: new Set() }
  const legacy = pairsFor(ours, [target])
  assert.equal(legacy.length, 1)
  assert.equal(Object.hasOwn(legacy[0], 'to_workspace'), false)
  for (const workspace of ['human', 'agent']) {
    const pairs = pairsFor(ours, [{ ...target, workspace }])
    assert.deepEqual(pairs, [{ ...legacy[0], to_workspace: workspace }])
    assert.equal(surveyId(aHead, pairs), surveyId(aHead, legacy))
  }
})

test('an estimate pairs on the Term of what it measures, not on the book-wide Term every estimate shares', () => {
  // ebrill2001modern/5|a against 4|d|a: both models are about 增值税 (E/23|a); only the openness estimates measure the
  // same thing. Pairing on 增值税 alone gave every estimate against every estimate (11 x 9 = 99 pairs).
  const head = new Set(['E/23|a'])
  const openness = { address: 'E/5|a|a|5|a', body: '', ...estimateTerms('贸易[[开放度@E/23|y]]越高，[[增值税@E/23|a]]收入越高', head, new Set(['E/23|y', 'E/23|a'])) }
  const general = { address: 'E/5|a|a|4|b', body: '', ...estimateTerms('高税率伴窄税基', head, new Set()) }
  assert.deepEqual([openness.specific, [...openness.terms]], [true, ['E/23|y']])
  assert.deepEqual([general.specific, [...general.terms]], [false, ['E/23|a']])
  const theirs = [
    // their estimate in the same book names 增值税 only through its head, and openness in its own text
    { address: 'E/4|d|a|a|7|a', body: '', kind: 'estimate', own: new Set(['E/23|y']), head: new Set(['E/23|a']) },
    { address: 'E/4|d|a|a|6|a', body: '', kind: 'estimate', own: new Set(['E/23|w']), head: new Set(['E/23|a']) },
    // another book's estimate sharing the head Term via term-sync still pairs with general
    { address: 'F/2|a|a|3|a', body: '', kind: 'estimate', own: new Set(['F/1|z']), head: new Set(['E/23|a']) },
  ]
  const pairs = pairsFor([openness, general], theirs)
  assert.deepEqual(pairs.map((p) => [p.from, p.to, p.shared]), [
    ['E/5|a|a|5|a', 'E/4|d|a|a|7|a', ['E/23|y']],
    ['E/5|a|a|4|b', 'F/2|a|a|3|a', ['E/23|a']],
  ])
})

test('the other side comes from every Literature tree, not from a search capped at 200 rows', () => {
  // The box's model search returned 200 rows of parts and heads, and ebrill2001modern/5|a and hansen2021demand/5|c|e
  // were not among them.
  const trees = [
    { cards: [
      { address: 'E/4|d|a', type: 'model', level: 'empirical', head: null },
      { address: 'E/4|d|a|a', type: 'model', level: null, head: 'E/4|d|a' },
      { address: 'E/5|a', type: 'model', level: 'empirical', head: null },
      { address: 'E/11|b|a', type: 'model', level: 'formal', head: null },
      { address: 'E/4|d|h', type: 'finding', level: null, head: null },
    ] },
    { cards: [
      { address: 'H/5|c|e', type: 'model', level: 'empirical', head: null },
      { address: 'H/1|c', type: 'finding', level: null, head: null },
    ] },
  ]
  assert.deepEqual(otherSide(trees, 'E/5|a'), { heads: ['E/4|d|a', 'H/5|c|e'], findings: ['H/1|c'] })
})

test('a judged pair is never judged again, in either direction, whatever the verdict', () => {
  // ebrill2001modern/5|a and 4|d|a: the 108 pairs of one model are the mirror of 132 of the other; a pair judged
  // not the same estimand wrote no Link, so without the record every later survey paid the judge again.
  const record = judgedKeys([
    { from: 'E/5|a|a|4|b', to: 'E/4|d|a|a|4|a' },
    { from: 'E/5|a|a|5|a', to: 'H/1|c' },
  ])
  const pairs = [
    { id: 'p1', from: 'E/4|d|a|a|4|a', to: 'E/5|a|a|4|b' },
    { id: 'p2', from: 'E/5|a|a|5|a', to: 'H/1|c' },
    { id: 'p3', from: 'E/4|d|a|a|4|a', to: 'E/5|a|a|5|a' },
  ]
  assert.deepEqual(unjudged(pairs, record).map((p) => [p.id, p.from, p.to]), [['p1', 'E/4|d|a|a|4|a', 'E/5|a|a|5|a']])
})

test('a judged pair is known by its two statements, so a move that renames both Cards does not judge it again', () => {
  // liu2026managing 2026-11-11: the Literature organize renamed the estimates of 6|a after their first judging, and
  // the next survey proposed 102 judged pairs again under their new addresses.
  const record = judgedKeys([{ from: 'L/6|a|a|3|b', to: 'L/13|a|a|4|c', from_fp: 'f1', to_fp: 't1' }])
  const pairs = [
    { id: 'p1', from: 'L/4|b|a|a|3|b', to: 'L/6|a|a|4|c', from_fp: 'f1', to_fp: 't1' },
    { id: 'p2', from: 'L/6|a|a|4|c', to: 'L/4|b|a|a|3|b', from_fp: 't1', to_fp: 'f1' },
    { id: 'p3', from: 'L/4|b|a|a|3|b', to: 'L/6|a|a|4|d', from_fp: 'f1', to_fp: 't2' },
  ]
  assert.deepEqual(unjudged(pairs, record).map((p) => [p.id, p.to]), [['p1', 'L/6|a|a|4|d']])
  // A record without fingerprints (written before this rule) still answers by address.
  assert.equal(unjudged([{ id: 'p1', from: 'A', to: 'B', from_fp: 'x', to_fp: 'y' }], judgedKeys([{ from: 'B', to: 'A' }])).length, 0)
})

test('a judged pair is still known when a move rewrote the Links inside the two statements', () => {
  // deming2015growing 2026-11-21: the organize moved group 9 to 7|a|8; every Link to a moved Card was rewritten, so
  // the zt statement fingerprints (which keep Links as written) changed and judged pairs were judged and paid again.
  const before = '估计：$\\beta=0.04$，见 [[D/9|a|a|2]] 与 [[样本@D/7|t]]。\n\n来源：[[D]] 表 A2'
  const after = '估计：$\\beta=0.04$，见 [[D/7|a|8|b|a|2]] 与 [[样本@D/10|t]]。\n\n来源：[[D]] §A 表 A2'
  assert.equal(statementKey(before), statementKey(after))
  assert.notEqual(statementKey(before), statementKey(after.replace('0.04', '0.05')), 'a changed value is a new statement')
  assert.notEqual(statementKey('见 [[A]]。'), statementKey('见。'), 'a Link stays in the statement, only its address is dropped')
  const record = judgedKeys([{ from: 'D/9|a|a|3', to: 'E/5|b', from_fp: 'f-old', to_fp: 't', from_sk: statementKey(before), to_sk: 'k2' }])
  const pairs = pairsFor(
    [{ address: 'D/7|a|8|b|a|3', body: after, statement_fingerprint: 'f-new', terms: new Set(['T']), specific: true }],
    [{ address: 'E/5|b', body: 'x', statement_fingerprint: 't', kind: 'estimate', own: new Set(['T']), head: new Set() }],
  ).map((p) => ({ ...p, to_sk: 'k2' }))
  assert.equal(pairs[0].from_sk, statementKey(after))
  assert.equal(unjudged(pairs, record).length, 0)
})

test('the judged record belongs to one box', () => {
  assert.notEqual(judgedFile({ ZT_CONFIG_DIR: 'D:\\zt-empirical-box\\config' }, 'C:\\h'), judgedFile({}, 'C:\\h'))
  assert.equal(judgedFile({}, 'C:\\h'), judgedFile({}, 'C:\\h'))
})

test('the judge gets messages of twelve pairs', () => {
  const pairs = Array.from({ length: 13 }, (_, k) => ({ id: `p${k + 1}`, from: 'A', to: 'B', kind: 'estimate', shared: ['T'] }))
  const m = messages(pairs, (at) => at)
  assert.equal(m.length, 2)
  assert.equal((m[0].match(/^## p/gm) || []).length, 12)
  assert.match(m[1], /^## p13/)
})

test('a judged Link goes into the **对应** section, before the source line, once', () => {
  const body = '规模大的企业更常要求社交技能。\n\n**估计**\n- 值：0.014。\n\n来源：[[A]] §5'
  const once = withCorrespondence(body, 'B/4|b|a|3|a', '对照 [[B/4|b|a|3|a]]：同一估计对象，方向一致。')
  assert.equal(once, '规模大的企业更常要求社交技能。\n\n**估计**\n- 值：0.014。\n\n**对应**\n对照 [[B/4|b|a|3|a]]：同一估计对象，方向一致。\n\n来源：[[A]] §5')
  assert.equal(withCorrespondence(once, 'B/4|b|a|3|a', 'x'), null)
  const twice = withCorrespondence(once, 'C/1', '反驳 [[C/1]]：符号相反。')
  assert.match(twice, /方向一致。\n反驳 \[\[C\/1\]\]：符号相反。\n\n来源/)
})

test('only a same-estimand verdict with a kind word becomes a Link; an estimate pair is written both ways', () => {
  const pairs = [
    { id: 'p1', from: 'A/1', to: 'B/1', kind: 'estimate' },
    { id: 'p2', from: 'A/1', to: 'C/1', kind: 'finding' },
    { id: 'p3', from: 'A/1', to: 'D/1', kind: 'estimate' },
    { id: 'p4', from: 'A/1', to: 'E/1', kind: 'estimate' },
    { id: 'p5', from: 'A/1', to: 'F/1', kind: 'finding' },
  ]
  const links = linksFromAnswers(pairs, [
    { pair: 'p1', same: true, verdict: 'agree', kind: '印证', reason: '两者都为正，在不确定性之内一致' },
    { pair: 'p2', same: true, verdict: 'disagree', kind: '反驳', reason: '符号相反。' },
    { pair: 'p3', same: false, verdict: 'not-comparable', kind: '对照', reason: '估计对象不同' },
    { pair: 'p4', same: true, verdict: 'agree', kind: '依赖', reason: '错误的关系词' },
    // the same estimand in other units: the judge's instructions give it 对照, and it is written
    { pair: 'p5', same: true, verdict: 'not-comparable', kind: '对照', reason: '同一估计对象，样本不同' },
  ])
  assert.deepEqual(links.map((l) => [l.pair, l.line, l.back]), [
    ['p1', '印证 [[B/1]]：两者都为正，在不确定性之内一致。', '印证 [[A/1]]：两者都为正，在不确定性之内一致。'],
    ['p2', '反驳 [[C/1]]：符号相反。', null],
    ['p5', '对照 [[F/1]]：同一估计对象，样本不同。', null],
  ])
})

test('a new survey leaves only its own message files; a model without an apply reads as no links', async () => {
  // ebrill2001modern/5|a on the live box (2026-11-09): a second survey of 7 messages left judge-8..10.md of the
  // first one beside them. hansen2021demand/5|c|e: no pair, so no apply, and check failed on a missing applied.json.
  const { writeMessages, readApplied } = await import('./dialogue.mjs')
  const fs = await import('node:fs')
  const os = await import('node:os')
  const path = await import('node:path')
  const out = fs.mkdtempSync(path.join(os.tmpdir(), 'dialogue-test-'))
  writeMessages(out, 'K/5|a', ['a', 'b', 'c'])
  const files = writeMessages(out, 'K/5|a', ['a'])
  assert.deepEqual(fs.readdirSync(out).filter((f) => f.startsWith('judge-')), ['judge-1.md'])
  assert.equal(files.length, 1)
  assert.deepEqual(readApplied(out).links, [])
  fs.rmSync(out, { recursive: true })
})

test('a Term most estimates of one model link (标准误, 设定) is the model\'s reporting frame and forms no pair', async () => {
  // dell2010persistent: 1,105 pairs among its own models, 483 on 标准误 (D/1|a|an) alone, ~98% on 标准误 with
  // other method Terms. Only a Term that tells one estimate apart from its siblings says what it measures.
  const { frameTerms } = await import('./dialogue.mjs')
  const se = 'D/1|a|an', hacienda = 'D/1|a|q', mita = 'D/1|a|a'
  const frame = frameTerms([[se], [se, hacienda], [se]])
  assert.deepEqual([...frame], [se])
  assert.deepEqual([...frameTerms([[se], [se]])], [], 'two estimates are too few to tell a frame')
  const head = new Set([mita])
  const ours = [
    { address: 'D/6|b|a|4|b', body: '', ...estimateTerms('', head, new Set([se, hacienda]), frame) },
    { address: 'D/6|b|a|4|c', body: '', ...estimateTerms('', head, new Set([se]), frame) },
  ]
  assert.deepEqual(ours.map((o) => [o.specific, [...o.terms]]), [[true, [hacienda]], [false, [mita]]])
  const theirs = [
    { address: 'D/7|b|a|4|b', body: '', kind: 'estimate', own: new Set([se]), frame: new Set([se]), head: new Set(['D/1|a|bf']) },
    { address: 'D/8|a|a|4|b', body: '', kind: 'estimate', own: new Set([se, hacienda]), frame: new Set([se]), head: new Set(['D/1|a|bj']) },
  ]
  assert.deepEqual(pairsFor(ours, theirs).map((p) => [p.from, p.to, p.shared]), [['D/6|b|a|4|b', 'D/8|a|a|4|b', [hacienda]]])
})

test('editing a card statement at a reused address reopens judgment instead of being masked by bare address key', () => {
  const before = '估计：$\\beta=0.04$。\n\n来源：[[D]] 表 2'
  const edited = '估计：$\\beta=0.19$。\n\n来源：[[D]] 表 2'
  const record = judgedKeys([
    { from: 'D/9|a|a|3', to: 'E/5|b', from_fp: 'f-old', to_fp: 't1', from_sk: statementKey(before), to_sk: 'k2' },
    { from: 'D/9|a|a|4', to: 'E/5|c', from_fp: 'f2-old', to_fp: 't2' },
  ])
  const pairs = [
    // Same address, edited statement -> must NOT be suppressed
    { id: 'p1', from: 'D/9|a|a|3', to: 'E/5|b', from_fp: 'f-new', to_fp: 't1', from_sk: statementKey(edited), to_sk: 'k2' },
    // Same address, unchanged statement -> still suppressed
    { id: 'p2', from: 'D/9|a|a|3', to: 'E/5|b', from_fp: 'f-old', to_fp: 't1', from_sk: statementKey(before), to_sk: 'k2' },
    // Fingerprint-only record with edited fingerprint at same address -> must NOT be suppressed
    { id: 'p3', from: 'D/9|a|a|4', to: 'E/5|c', from_fp: 'f2-new', to_fp: 't2', from_sk: 'k3', to_sk: 'k4' },
  ]
  assert.deepEqual(unjudged(pairs, record).map((p) => [p.id, p.from, p.to]), [
    ['p1', 'D/9|a|a|3', 'E/5|b'],
    ['p2', 'D/9|a|a|4', 'E/5|c'],
  ])
})

test('termSyncStats counts total inspected terms and cross-book synced terms', () => {
  const eq = new Map([
    ['E/1|a', ['F/2|b']],           // cross-book synced
    ['E/1|b', ['E/1|c']],           // same-book link only, not cross-book synced
    ['E/1|d', []],                  // unsynced
    ['E/1|e', ['E/1|f', 'G/9|a']],  // has at least one cross-book link -> synced
  ])
  assert.deepEqual(termSyncStats(eq), { total_terms: 4, synced_terms: 2 })
})

test('statementKey ignores generated **对应** section so writing a correspondence link to C does not invalidate A-B', () => {
  const base = '估计：$\\beta=0.04$。\n\n**依据**\n依赖 [[D/1]]。\n\n来源：[[D]] 表 2'
  const withCorr = withCorrespondence(base, 'C/9|a', '印证 [[C/9|a]]：方向一致。')
  assert.equal(statementKey(base), statementKey(withCorr))
  assert.notEqual(statementKey(base), statementKey(base.replace('0.04', '0.09')))
})

test('statementKey includes inline bold and Markdown sections after correspondence', () => {
  for (const heading of ['**量级**：', '## 量级\n']) {
    const body = '估计\n\n**对应**\n印证 [[B/5]]。\n\n' + heading + '1'
    assert.notEqual(statementKey(body), statementKey(body.replace(/1$/, '9')))
  }
})

test('termSyncEquivs reads only explicit 等义术语 links and ignores ordinary cross-book citations', () => {
  const body = '## 释义\n该术语定义参见 [[OtherBook/1|a]]。\n\n等义术语：[[F/2|b]]、[[G/3|c]]\n\n来源：[[E]] §1'
  assert.deepEqual(termSyncEquivs(body), ['F/2|b', 'G/3|c'])
  const unsynced = '## 释义\n参见 [[OtherBook/1|a]]。\n\n来源：[[E]] §1'
  assert.deepEqual(termSyncEquivs(unsynced), [])
  assert.notEqual(
    surveyId('K/5|a', [{ id: 'p1', from: 'K/5|a|1', to: 'M/1|a', from_sk: 's1', to_sk: 't1' }]),
    surveyId('K/5|a', [{ id: 'p1', from: 'K/5|a|1', to: 'N/2|b', from_sk: 's1', to_sk: 't2' }]),
  )
})
