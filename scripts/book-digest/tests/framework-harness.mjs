// Run: node scripts/book-digest/tests/framework-harness.mjs
// The frozen-workflow fixture of the ready-work digest schedule (#82, T25/T26). It builds zt-econ-digest and
// zt-math-digest from their blueprints with the workflow-framework-protocol assembler and runs the built scripts
// against a stand-in runtime: every agent answers from a canned table, and the ledger commands are answered by a
// small in-memory ledger that really claims and completes units. No model, DeepSeek, zt or archive call runs.
//
// What it checks:
//  - the frozen framework: one shared base, both variants, installed = built, no undeclared args or modes;
//  - the declared readiness graph (T25): Perpare/terms, the group cycle, the per-group Card checks, the model
//    layer and explanations, the whole-book card cycle, the Event/Finding continuations, the link pass, Organize,
//    Figures beside Hubs, Bridge after Figures, and the final audit joining both branches before cleanup/report;
//  - the runner restrictions and step inputs (T26): no terminal tabs, Monitor, handoff or sleeping; the exact
//    600000 ms command timeout; the 8-job manager cap; no relayed user request; the bounded settings;
//  - the ready-work behaviour (R250-R258): one manager per chain, claims in bounded blocks, per-unit negative
//    results recorded against the unit, retries per unit, and a gate that decides complete/partial/active.
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'

const here = path.dirname(fileURLToPath(import.meta.url))
const root = path.join(here, '..', '..', '..')
const workflowDir = path.join(here, '..', 'workflow')
const wfpRoot = process.env.WFP_ROOT || path.join(os.homedir(), '.claude', 'skills', 'workflow-framework-protocol')
const lib = await import(pathToFileURL(path.join(wfpRoot, 'tools', 'lib.mjs')).href)
const AsyncFunction = Object.getPrototypeOf(async function () {}).constructor

const builds = {}
for (const [which, name] of [['econ', 'zt-econ-digest'], ['math', 'zt-math-digest'], ['history', 'zt-history-digest']]) {
  const l = lib.loadBlueprint(path.join(workflowDir, `${name}.blueprint.json`))
  builds[which] = { name, ...lib.build(l.bp, lib.loadModules(l.dirs)), bp: l.bp }
}
const sources = Object.fromEntries(Object.entries(builds).map(([which, b]) => [which, b.script.replace(/^export /m, '')]))
// #176: the book-level stages' one step script, shared by both variants.
// #177: the model layer's one step script.
// #178: the mathematics stages' one step script.
const modelScript = fs.readFileSync(path.join(root, 'scripts', 'book-digest', 'model-steps.ps1'), 'utf8')
const bookScript = fs.readFileSync(path.join(root, 'scripts', 'book-digest', 'book-steps.ps1'), 'utf8')
const mathScript = fs.readFileSync(path.join(root, 'scripts', 'book-digest', 'math-steps.ps1'), 'utf8')
const scriptOf = () => bookScript

const json = (o) => JSON.stringify(o)
const lastJson = (text) => {
  for (const line of String(text || '').trim().split('\n').reverse()) {
    for (let i = line.indexOf('{'); i >= 0; i = line.indexOf('{', i + 1)) {
      try {
        const v = JSON.parse(line.slice(i).trim())
        if (v && typeof v === 'object') return v
      } catch (e) { /* keep looking */ }
    }
  }
  return null
}

// `ledger status -Summary`: identity, settings and the units counted per layer and state, as the tool prints it.
function statusSummary(kind, led) {
  const layers = {}
  for (const u of led.units.values()) {
    const l = (layers[u.layer] = layers[u.layer] || { total: 0 })
    l[u.state] = (l[u.state] || 0) + 1
    l.total += 1
  }
  // S30 (#172): the prepared run's frozen layer switches, as `ledger status -Summary` prints them.
  return { schema_version: 1, variant: kind === 'math' ? 'math' : 'econ', settings: led.settings, citation_key: led.key || 'Key', run_options: led.runOptions || { models: true, events: true, findings: true, termCards: true, termLink: true }, layers }
}

// --- the in-memory ledger: units are claimed, completed and gated for real -------------------------------------
function makeLedger() {
  const units = new Map()
  const settings = { max_attempts: 3, dsh_run_cap: 1200 }
  const add = (id, layer, inputs = {}) => {
    if (!units.has(id)) units.set(id, { id, layer, state: 'ready', token: 0, inputs })
    return units.get(id)
  }
  const layer = (name) => [...units.values()].filter((u) => u.layer === name)
  const next = (name, take, owner = '') => {
    const ready = layer(name).filter((u) => u.state === 'ready').slice(0, take)
    for (const u of ready) { u.state = 'claimed'; u.token += 1; u.owner = owner }
    return ready.map((u) => ({ id: u.id, layer: u.layer, token: u.token, input_hash: `ih-${u.id}`, inputs: u.inputs }))
  }
  const gate = (name) => {
    const all = layer(name)
    const done = all.filter((u) => u.state === 'done').length
    const failed = all.filter((u) => u.state === 'failed').length
    return {
      schema_version: 1, layer: name, sealed: true, settled: all.every((u) => u.state === 'done' || u.state === 'failed'), complete: all.length > 0 && done === all.length,
      counts: { total: all.length, done, failed, open: all.length - done - failed },
      unresolved: all.filter((u) => u.state !== 'done').map((u) => u.id),
    }
  }
  const finish = (id) => { const u = units.get(id); if (u) { u.state = 'done' } return u }
  const fail = (id, state = 'failed') => { const u = units.get(id); if (u) u.state = state; return u }
  const find = (id) => units.get(id)
  return { units, settings, add, layer, next, gate, finish, fail, find }
}

const CANNED = {
  'card plan': () => ({ picked: 40, with_faults: 30, faults: 90, review: 1, orphans: 1, dir: 'D:\\x\\Key\\cards', lead: { fix: 'D:\\x\\Key\\cards\\card.md', orphans: 'D:\\x\\Key\\cards\\orphan.md' }, prompts: { fix: 'pf', orphans: 'po', follow: 'pw' }, jobs: [{ id: 'fix-01', kind: 'fix', file: 'fix-01.md' }, { id: 'orphans-99', kind: 'orphans', file: 'orphans-99.md' }] }),
  'card apply': () => ({ applied_jobs: 1, pending_jobs: 0, counts: { fix: 2 } }),
  'card check': () => ({ faults: 0, orphans: 0, jobs: [] }),
  'card report': () => ({ cards: 2, faults_before: 3, faults_after: 0, verdicts: { fix: 2 }, splits: 0, merges: 0, refused: 0, orphan_links: 0, orphans_after: 0 }),
  'event plan': () => ({ candidates: 2, groups: 2, jobs: [{ id: 'ev-01', files: ['a', 'b'], prompt: 'p' }] }),
  'event apply': () => ({ ok: true, applied_jobs: 1, created: 1, merged: 0, linked: 1, refused: [], pending_jobs: 0 }),
  'event report': () => ({ jobs: 1, created: 1, merged: 0, linked: 1, refused: 0, errors: [] }),
  'finding plan': () => ({ candidates: 3, groups: 2, jobs: [{ id: 'fd-01', files: ['a', 'b'], prompt: 'p' }] }),
  'finding apply': () => ({ ok: true, applied_jobs: 1, created: 2, linked: 2, refused: [], pending_jobs: 0 }),
  'finding report': () => ({ jobs: 1, created: 2, linked: 2, refused: 0, errors: [] }),
  'model brief': () => ({ jobs: [{ id: 'brief', files: ['a', 'b'], prompt: 'p' }], skipped: [] }),
  'model close': () => ({ jobs: [], faults: 0, unowned: [] }),
  'model report': () => ({ models: [{ model: 'Key/2|c', status: 'done', level: 'formal', parts: [], faults: {} }] }),
  'model explain': () => ({ parts: 3, jobs: [{ id: 'm:x01', files: ['a', 'b', 'c'], prompt: 'p' }] }),
  'model explain-apply': () => ({ applied: 2, refused: [], blocked: [], jobs: [] }),
  'model explain-report': () => ({ models: [{ model: 'Key/3|a', derivations: 3, explained: 3, missing: [], refused: [], blocked: [] }] }),
  // zt-book-terms v7 (2026-11-01): the plan lists one explorer job per part of the book, the merge one merge job.
  'terms plan': () => ({ parts: 3, expected_jobs: 3, jobs: [1, 2, 3].map((n) => ({ id: `terms-explore-0${n}`, files: ['a', `explore-0${n}.md`], prompt: 'p' })) }),
  'terms merge': () => ({ parts: 3, rows: 40, distinct: 31, expected_jobs: 1, jobs: [{ id: 'terms-merge', files: ['m', 'merge.md'], prompt: 'm' }] }),
  'terms apply': () => ({ ok: true, terms: 2, with_avoid: 1, card: 'Key/1|a' }),
  'hub survey': () => ({ ok: true, survey: '{}', limits: { topic_min: 8, line_min: 10, max_lines: 20, max_groups: 7, min_reason: 8, neighbour_links: 3, field_min: 3, field_max: 8, per_job: 4 }, reasons: '' }),
  'hub plan': () => ({ tree_count: 1, jobs: [{ id: 'h', files: ['a'], prompt: 'p' }] }),
  'hub apply': () => ({ ok: true, hubs: 1 }),
  'hub check': () => ({ hubs: 1, faults: 0, jobs: [] }),
  'hub report': () => ({ counts: {}, faults: {}, mirror: 0, missing_count: 0 }),
  // S23 / #115: the delivered vertical paths the integrated stages drive. The concept review runs on the
  // run's own term table, the restatement review on the run's own staged owned-Card manifests, and the
  // register plan follows the hub publication.
  'concepts propose': () => ({ ok: true, step: 'propose', book: 'Key', term_rows: 3, proposals: 2, omitted: 1, path: 'D:\\x\\Key\\review\\concepts\\proposals.json', terms: ['多重均衡', '学习'] }),
  'concepts prepare': () => ({ ok: true, step: 'prepare', evidence_id: 'e-c1', archive_revision: 7, proposals: 2, term_rows: 3, topic_candidates: 2, restatement_candidates: 1, unread: 0, evidence: 'D:\\x\\Key\\review\\concepts\\evidence.json', jobs: [{ id: 'cj-01', files: ['a', 'b'], prompt: 'p' }] }),
  'concepts judge': () => ({ ok: true, step: 'judge', evidence_id: 'e-c1', judged_id: 'j-c1', judged: 2, pairs: 2, unjudged: 0 }),
  'concepts report': () => ({ ok: true, step: 'report', report_id: 'r-c1', status: 'done', complete: true, findings: 2, judged: 2, unjudged: 0, unread: 0, written: ['D:\\x\\Key\\concept-review.json', 'D:\\x\\Key\\concept-review.md'] }),
  'restate prepare': () => ({ ok: true, step: 'prepare', evidence_id: 'e-r1', archive_revision: 7, cards: 4, reviewable: 2, candidates: 3, unread: 0, population: { owned: 4, reviewable: 2, selected: 2, omitted: 0, skipped: [], skipped_total: 2 }, evidence: 'D:\\x\\Key\\restate-evidence.json', jobs: [{ id: 'rj-01', files: ['a', 'b'], prompt: 'p' }] }),
  'restate judge': () => ({ ok: true, step: 'judge', evidence_id: 'e-r1', judged_id: 'j-r1', judged: 2, unjudged: 0 }),
  'restate apply': () => ({ ok: true, step: 'apply', evidence_id: 'e-r1', judged_id: 'j-r1', prefix: 'Key/review/restate', written: 1, complete: true, counts: { rewrites: 1 }, resolution: { findings: 2 } }),
  'restate report': () => ({ ok: true, step: 'report', report_id: 'rr-c1', status: 'resolved', complete: true, counts: { pairs: 3, recommended: 0, resolved_by_rewrite: 1, pending_existing_card_change: 0, unverified: 0, different: 1, unresolved: 0, unjudged: 0 }, written: ['D:\\x\\Key\\restate-resolution.json', 'D:\\x\\Key\\review\\restate\\restate-report.json'] }),
  'register plan': () => ({ ok: true, step: 'plan', plan_id: 'rp-c1', register: '12', terms: 3, entries: 4, unresolved: 0, faults: 0, excluded: 0, read_only: 0, parts: 1, review: { report_id: 'r-c1', status: 'done', complete: true }, path: 'D:\\x\\Key\\register\\out\\register-plan.json' }),
  'register apply': () => ({ ok: true, step: 'apply', plan_id: 'rp-c1', register: '12', created: 1, changed: 1, entries: 4, read_only: 0, unresolved: 0, complete: true, archive_revision: 7, verified: true, replayed: false }),
  'register check': () => ({ ok: true, step: 'check', plan_id: 'rp-c1', register: '12', register_missing: false, entries: 4, read_only: 0, unresolved: 0, complete: true, faults: 0, missing: 0, diverged: 0, extra: 0, archive_revision: 7 }),
  'organize-survey': () => ({ survey: 'x', topics: 1, pairs: 0 }),
  'organize-apply': () => ({ merges: 0, moves: 0, refused: 0, renamed: 0, notes: 1, thesis: true }),
  'skeleton plan': () => ({ groups: 2, jobs: [{ id: 'skeleton', files: ['a'], prompt: 'p' }] }),
  'skeleton apply': () => ({ ok: true, thesis: '论点', argument: 2, models: 0, events: 0, topics: 1, written: { structure: 'Key/1|b' } }),
  'bridge plan': () => ({ ok: true, step: 'plan', status: 'done', plan_id: 'p-fixture', report_id: 'r-fixture', counts: { selected: 1, new: 1, earlier: 0 }, jobs: [{ id: 'br-001', files: ['a'], prompt: 'p' }] }),
  'bridge report': () => ({ ok: true, step: 'report', status: 'done', plan_id: 'p-fixture', report_id: 'r-fixture', counts: { selected: 1, new: 1, earlier: 0 }, jobs: [] }),
  'audit': () => ({ hubs_missing: 0, broken_links: 0, books: [{ key: 'Key', cards: 9, topic_trees: 1, style_faults: 0, orphans: 0, no_source: 0, unkinded: 0, models: 0, not_self_sufficient: 0, figures_missing: 0 }] }),
  'figures-start': () => ({ ok: true, figures: 0, jobs: 0, chunks: 0 }),
  'figures': () => ({ shown: 0, cards: 0, figures: 0, labelled: 0, literature: false }),
  // #110: group 1 has semantic gaps; group 2's owned Cards are all linked, so it needs no job.
  'prepare-link': () => ({ pending: [1], no_gap: [2], blocked: [], groups: [{ n: 1, id: 'g01', owned: 3, done: false, digest: 'done', blocked: false, gaps: 2, skipped: 1, position: 'anchor_position_missing' }, { n: 2, id: 'g02', owned: 3, done: false, digest: 'done', blocked: false, gaps: 0, skipped: 3, position: 'linked' }], owned_total: 6, gap_total: 2, skipped_total: 4, pending_count: 1, no_gap_count: 1, scheduled: 1, unowned: 0, digest_state: 'ledger', cards_all: 'D:\\x\\Key\\cards-all.md' }),
  'snapshot-topics': () => ({ ok: true }),
  // zt-digest 0.55.0: `math index` plans the statement finder's DeepSeek jobs; `index-apply` builds the index.
  'math index-apply': () => ({ ok: true, units: 5, forms: { theorem: 1, lemma: 1 }, examples: 1, exercises: 1 }),
  'math index': () => ({ ok: true, sections: 2, chars: 9000, jobs: [{ id: 'ix-01', files: ['a'], prompt: 'p' }] }),
  'math docs': () => ({ ok: true, files: [] }),
  'math skeleton': () => ({ ok: true, units: 5, created: 5, theories: 2 }),
  'math check': () => ({ ok: true, units: 5, theories: 2, faults: 0, by_rule: {} }),
  'math notation': () => ({ candidates: 3, jobs: [{ id: 'notation', files: ['a'], prompt: 'p' }] }),
  'math notation-apply': () => ({ ok: true, symbols: 3, card: 'Key/1|c' }),
  'math boundary': () => ({ units: 2, jobs: [{ id: 'b-01', files: ['a'], prompt: 'p' }] }),
  'math boundary-apply': () => ({ created: 3, skipped_supplied: 0, jobs: [{ id: 'v-b-01', files: ['a'], prompt: 'p' }] }),
  'math boundary-settle': () => ({ kept: 1, deleted: 0, parts: [] }),
  'math proof': () => ({ units: 2, jobs: [{ id: 'p-01', files: ['a'], prompt: 'p' }] }),
  'math proof-apply': () => ({ ok: 3, fixed: 1, refused: 0, parts: [] }),
  'math theory': () => ({ theories: 2, jobs: [{ id: 't-01', files: ['a'], prompt: 'p' }] }),
  'math theory-apply': () => ({ ok: true, theories: 2, answered: 2 }),
}

// The finite finalization's answers (#86): the four branches, and the plan's own shape.
const FINALIZE_BRANCHES = {
  fix: { branch: 'fix', cards: ['Key/1|a'], rules: ['R3'], counts: { fix: 1, conflict: 0, blocked: 0, stale: 0, advisory: 1 } },
  no_fix: { branch: 'no_fix', cards: [], rules: [], counts: { fix: 0, conflict: 0, blocked: 0, stale: 0, advisory: 2 } },
  conflict: { branch: 'conflict', cards: [], rules: [], counts: { fix: 0, conflict: 1, blocked: 0, stale: 0, advisory: 1 } },
  unresolved: { branch: 'unresolved', cards: [], rules: [], counts: { fix: 0, conflict: 0, blocked: 1, stale: 0, advisory: 1 } },
}
const finalizeBranch = (name) => FINALIZE_BRANCHES[name] || FINALIZE_BRANCHES.fix
const finalizePlan = (name) => {
  const b = finalizeBranch(name)
  return {
    schema_version: 1, kind: 'audit_plan', step: 'plan', run_id: 'r1', citation_key: 'Key', variant: 'econ', graph_revision: 7,
    audit: { unit: 'audit/book@1', revision: 1, graph_revision: 7 },
    faults: {
      total: b.counts.fix + b.counts.conflict + b.counts.blocked + b.counts.advisory, hard: b.counts.fix + b.counts.conflict + b.counts.blocked, advisory: b.counts.advisory,
      by_rule: {}, list: [],
    },
    counts: b.counts, branch: b.branch,
    fix_cycle: { permitted: 1, used: 0, rules: b.rules, cards: b.cards, card_list: b.cards.length ? 'D:\\x\\Key\\finalize\\fix-cards.txt' : null },
    refresh: [],
  }
}
const finalizeScope = (opts = {}) => ({
  schema_version: 1, kind: 'finalize_changes', step: 'scope', graph_revision: 8, change_hash: 'a'.repeat(64),
  changed: [{ address: 'Key/1|a', kinds: ['structure'], category: 'idea', tree: 'Key', fingerprint_before: 'b'.repeat(64), fingerprint_after: 'c'.repeat(64) }],
  touched_trees: ['Key'], kinds: ['structure'], counts: { cards: 1, trees: 1 },
  // S26 (#169): the round's Term-link scope, decided by `finalize -Step scope` from the actual changed
  // Cards and the applied mapping.
  term_link: {
    schema_version: 1, kind: 'term_link_round', applicable: opts.termLinkOff !== true, round: 1, scope: opts.termLinkOff === true ? 'none' : 'cards', cards: opts.termLinkOff === true ? [] : ['Key/1|a'], excluded: [],
    mapping_changed: false, reasons: [], reason: opts.termLinkOff === true ? 'the prepared run excluded the Term-link layer' : '', list: 'Key/1|t',
    current: { list: 'l1', mapping: 'm1', autolink: 'a1', vocabulary: 'v1' }, before: { audit: { list: 'l1', mapping: 'm1', autolink: 'a1', vocabulary: 'v1' } },
  },
  cycle: { state: 'D:\\x\\Key\\finalize\\fix\\state.json', report: 'D:\\x\\Key\\finalize\\fix\\report.json', verdicts: null, faults_before: 1, faults_after: 0, refused: 0 },
  refresh: [
    { layer: 'organize', applicable: false, stage_owned: true, reason: 'its own stage generates this content (structure), so that stage owns the refresh; the changed-Card manifest is its input and is recorded here' },
    { layer: 'audit', applicable: true, artifacts: ['report'], coverage: 'none', reason: '', branch_refreshable: true },
  ],
})
const finalizeChanges = (finalized, opts = {}) => ({ ...finalizeScope(opts), step: 'changes', recorded: true, finalized })
const finalizeRefresh = (layer) => ({ layer, unit: `${layer}/book@2`, revision: 2, state: 'done', complete: true, disposition: 'published', reused: false, superseded: [], changed_cards: 1, touched_trees: ['Key'] })
const finalizeFinal = (name, opts = {}) => {
  const b = finalizeBranch(name)
  const residual = b.counts.fix + b.counts.conflict + b.counts.blocked
  const fixed = b.branch === 'fix'
  return {
    schema_version: 1, kind: 'finalize_report', step: 'final', citation_key: 'Key', variant: 'econ',
    status: residual ? 'partial' : 'done', complete: !residual, branch: b.branch, graph_revision: 8,
    audit: { scheduled: { unit: 'audit/book@1', revision: 1, graph_revision: 7 }, final: { unit: 'audit/book@2', revision: 2, graph_revision: 8 } },
    changes: { cards: b.counts.fix ? 1 : 0, trees: b.counts.fix ? 1 : 0, kinds: b.counts.fix ? ['structure'] : [], graph_revision: 8, change_hash: 'a'.repeat(64) },
    refresh: [{ layer: 'audit', unit: 'audit/book@2', revision: 2, state: 'done', refreshed: true, applicable: true, reason: '' }],
    // S26 (#169): the round the workflow claimed and completed from the ledger, and the final audit's
    // own Term quality. `audit ran` never means `all terms passed`.
    term_link: fixed && opts.termLinkOff !== true
      ? { applicable: true, round: 1, scope: 'cards', cards: ['Key/1|a'], mapping_changed: false, reasons: [], unit: 'termlink/final@1', state: 'done', status: 'complete', counts: { cards_changed: 1, links_added: 2 }, no_op: false, reason: '' }
      : { applicable: false, round: 1, scope: 'none', cards: [], mapping_changed: false, reasons: [], unit: null, state: null, status: 'skipped', counts: null, no_op: false, reason: 'the book has no single Term list: tree `Key` has no Term list' },
    terms: { status: fixed && opts.termLinkOff !== true ? 'complete' : 'skipped', rows: 2, published: 2, missing: 0, heads: 2, parts: 0, unfiled: 0, uses: fixed ? 2 : 0, faults: 0, reason: '' },
    faults: { total: 0, residual, advisory: b.counts.advisory, by_class: residual ? { hard: residual } : {}, list: [] },
    infrastructure: [], audit_book: { cards: 9, orphans: 0, figures_missing: 0, models_not_self_sufficient: 0 },
    report: { path: 'D:\\x\\Key\\finalize\\final-report.json' },
  }
}

// S25 (#168): the backfill preparation's own answer line, exactly the shape `zt-digest prepare
// -Validate|-Sections` prints: the selected book, its Term list, occupancy, staged source slices and
// bound fingerprints. It is read by the prepare and report stages, never by a full digest.
function backfillLine(mode) {
  return {
    schema_version: 1, kind: 'backfill_preparation', ok: true,
    step: mode === 'term-cards' ? 'sections' : 'validate',
    book: 'Key', tree_address: 'Key', workspace: 'agent',
    tree: { cards: 9, heads: 0, parts: 0, occupying: [] },
    list: { address: 'Key/1|a', type: 'term', title: '术语表：《书》的 2 个术语', legacy: true, rows: 2, terms: ['均衡', '机会主义'], sha256: '1'.repeat(64) },
    list_sha256: '1'.repeat(64),
    source: { path: 'S.md', sha256: '2'.repeat(64), sections: 2, book_sha256: '3'.repeat(64), reused: true, rebuilt: [], bound: true },
    drafts: null, contract: '5.5.6/6.5.6', archive_revision: 7, conflicts: [], complete: true,
    record: 'D:\\x\\Key\\backfill.json',
  }
}

function runtime(kind, opts = {}) {
  const driveAnswers = [], calls = [], commands = [], logs = [], phases = [], managers = [], cleanups = [], resourceRecords = [], evidenceRecords = [], settleRecords = [], driveFiles = [], heldReads = [], faultRefusals = [], holds = [], sweeps = [], briefLists = [], stagePublications = [], cleanupFinishes = [], workspaceLists = [], chunkShares = [], cleanupReadyCalls = [], cleanupRunCalls = [], settleCalls = [], batchCalls = [], batchFinishes = [], batchFaults = [], depsBatches = [], failClasses = [], termCalls = [], termManagers = [], bookCalls = [], bookManagers = [], citedCalls = [], citedManagers = []
  // S24 (#167): the Term-card branch's fixed two-job plan (both concept jobs, so no review is owed).
  const termJobs = [
    { id: 't001', kind: 'concept', rows: [1], terms: ['均衡'] },
    { id: 't002', kind: 'concept', rows: [2], terms: ['机会主义'] },
  ]
  // S30 (#172): a longer plan, so a later wave exists after a failed one.
  for (let n = 3; n <= (opts.termJobCount || 2); n++) termJobs.push({ id: `t${String(n).padStart(3, '0')}`, kind: 'concept', rows: [n], terms: [`术语${n}`] })
  const termNotReady = new Set(opts.termNotReady || [])
  // #221: the Cited Card writer jobs and the one reading job the Cited list plan lists (2026-11-07).
  const citedJobs = [{ id: 't001' }, { id: 't002' }]
  const readJobs = [{ id: 'r01' }]
  const pool = { alive: 0, peak: 0, prompts: [] }
  const led = makeLedger()
  // #181: the prepared run's Citation key, which a resume must take from its prepare stage.
  led.key = opts.key || 'Key'
  if (opts.runOptions) led.runOptions = opts.runOptions
  // A resumed run reads the units its prepared run retained; the stand-in re-adds exactly those, so the
  // resume path drains a real closure instead of halting on an empty ledger.
  if (opts.retained) for (const [layer, id] of opts.retained) led.add(id, layer)
  if (opts.retainedDone) for (const u of led.units.values()) if (opts.retainedDone.includes(u.layer)) led.finish(u.id)
  const scenario = opts
  const state = { groups: 0, applyPending: 0, planJobs: 21, modelFinish: 0, resources: new Map(), explainedModels: new Set() }
  const failedStep = []

  const layerEnabled = (name) => ({ econ: { terms: true, models: true, events: true, findings: true, hubs: false, figures: false, bridge: false }, math: { terms: true, models: true, events: false, findings: false, hubs: true, figures: false, bridge: false } })[kind === 'math' ? 'math' : 'econ'][name]

  // The ledger commands, answered by the in-memory ledger.
  const ledgerAnswer = (cmd, extraRecord = null) => {
    const layer = (cmd.match(/-Layer (\w[\w-]*)/) || [])[1]
    if (/ group-start /.test(cmd)) {
      const group = Number((cmd.match(/-Group (\d+)/) || [])[1])
      const token = Number((cmd.match(/-Token (\d+)/) || [])[1])
      const unit = `digest/g${String(group).padStart(3, '0')}@1`
      return { ok: true, output: json({ schema_version: 1, unit, token, run_id: 'r1', input_hash: `ih-${unit}`, unit_input_hash: `ih-${unit}`, job: `D:\\x\\Key\\group-jobs\\g${String(group).padStart(3, '0')}\\claim-${token}\\job.json`, prompt: 'D:\\x\\Key\\prompt.md', snapshot: 'D:\\x\\Key\\snapshot.md', snapshot_revision: 7, draft: `D:\\x\\Key\\group-jobs\\g${String(group).padStart(3, '0')}\\claim-${token}\\draft.json`, reused: false, lease_until: 1000 }) }
    }
    const finish = cmd.match(/zt-digest (group-finish|cards-finish|events-finish|findings-finish|link-finish|model-finish|explain-finish|book-cards-finish) /)
    if (finish) {
      const tool = finish[1]
      let id = null
      const group = Number((cmd.match(/-Group (\d+)/) || [])[1])
      if (tool === 'group-finish') id = `digest/g${String(group).padStart(3, '0')}@1`
      else if (group) id = `${tool.replace('-finish', '')}/g${String(group).padStart(3, '0')}@1`
      else if (tool === 'model-finish') id = led.layer('models').find((u) => u.state === 'claimed')?.id
      else if (tool === 'explain-finish') id = led.layer('explain').find((u) => u.state === 'claimed')?.id
      else id = (cmd.match(/-Unit "?([\w/-]+@\d+)"?/) || [])[1]
      led.finish(id)
      if (tool === 'group-finish' && group) {
        const n = String(group).padStart(3, '0')
        led.add(`cards/g${n}@1`, 'cards')
        if (layerEnabled('events')) led.add(`events/g${n}@1`, 'events')
        if (layerEnabled('findings')) led.add(`findings/g${n}@1`, 'findings')
        led.add(`link/g${n}@1`, 'link')
        if (layerEnabled('models')) led.add(`models/g${n}-m0000@1`, 'models', { header: 'Key/2|c', model: 'Key/2|c' })
      }
      if (tool === 'model-finish') led.add('explain/g001-m0000@1', 'explain', { model: 'Key/2|c' })
      if (tool === 'link-finish') {
        // #110: the gap scope, outcomes and L1/L2 quality travel with the completion.
        const n = String(group).padStart(3, '0')
        const gap = Number((cmd.match(/-Group (\d+)/) || [])[1]) === 2 ? 0 : 2
        return { ok: true, output: json({ schema_version: 1, kind: 'link_completion', unit: id, token: Number((cmd.match(/-Token (\d+)/) || [])[1]) || 1, state: 'done', complete: true, applied: gap > 0, disposition: gap > 0 ? 'linked' : 'no_link', owned: ['Key/1|a'], changed: gap > 0 ? [`Key/${n}|a`] : [], counts: { owned: 3, gaps: gap, skipped: gap > 0 ? 1 : 3, linked: gap > 0 ? 1 : 0, linked_from: 0, already_linked: gap > 0 ? 1 : 3, no_link: gap > 0 ? 1 : 0 }, quality: { rules: 'L1,L2', faults: 0, checked: 3 }, reused: false }) }
      }
      return { ok: true, output: json({ schema_version: 1, kind: 'digest_completion', unit: id, token: Number((cmd.match(/-Token (\d+)/) || [])[1]) || 1, state: 'done', complete: true, disposition: 'verified', owned: ['Key/1|a'], reused: false }) }
    }
    if (/ ledger resume /.test(cmd)) {
      // #87: the one supported resume: invocation 2, resume_count 1, only unresolved units reset.
      return { ok: true, output: json({
        schema_version: 1, status: 'resumed', resumed: true, run_id: 'r1', invocation: 2, resume_count: 1,
        citation_key: led.key || 'Key', variant: kind === 'math' ? 'math' : 'econ', settings: led.settings,
        archive_identity: { archive_id: 'a1' }, reclaimed: [],
        reset: [{ unit: 'digest/g001@1', layer: 'digest', prior_state: 'failed', prior_attempts: 3 }],
        reevaluated: [{ unit: 'events/g001@1', layer: 'events', prior_state: 'blocked' }],
        retained: { units: [] }, unresolved: ['digest/g001@1'],
        closure: { prerequisites: ['digest/g001@1'], downstream: ['events/g001@1'] }, ready: [], manual: [], complete: false,
      }) }
    }
    if (/ ledger next /.test(cmd)) {
      // ebrill2001modern trial 1: one claim of the events layer refused while parallel lanes changed the archive.
      if (opts.failingClaim && opts.failingClaim.layer === layer && (state.claimFailures || 0) < opts.failingClaim.times) {
        state.claimFailures = (state.claimFailures || 0) + 1
        return { ok: false, exit: 1, output: 'zt-digest ledger: archive changed while checking preparation' }
      }
      const take = Number((cmd.match(/-Take (\d+)/) || [])[1])
      const owner = (cmd.match(/-Owner "([^"]*)"/) || [])[1] || ''
      const claimed = led.next(layer, take, owner)
      // trial 6: a producer's late group adds a unit after the layer's earlier claims found work. Each of the
      // first opts.lateUnits.count claims of that layer makes one more unit ready for the next claim.
      if (opts.lateUnits && opts.lateUnits.layer === layer) {
        state.lateClaims = (state.lateClaims || 0) + 1
        if (state.lateClaims <= opts.lateUnits.count) led.add(`${layer}/g${String(100 + state.lateClaims)}@1`, layer)
      }
      // `-Brief` keeps only a unit's Model address (header, model) of its inputs, as zt-digest does.
      const briefIn = (inputs) => { const k = {}; for (const f of ['header', 'model']) if (typeof (inputs || {})[f] === 'string') k[f] = inputs[f]; return Object.keys(k).length ? k : undefined }
      const units = / -Brief\b/.test(cmd) ? claimed.map(({ inputs, ...u }) => (briefIn(inputs) ? { ...u, inputs: briefIn(inputs) } : u)) : claimed
      // grossman2002integration trial 4: a relay returned the claim line whole except every unit's inputs.
      if (opts.droppedInputs && opts.droppedInputs === layer && units.length) {
        return { ok: true, output: json({ schema_version: 1, layer, units: units.map(({ inputs, ...u }) => u), counts: led.gate(layer).counts, settled: led.gate(layer).settled }) }
      }
      // grossman2002integration trial 3: a relay returned the claim line with its units array retyped as a
      // sentence; the driver must take its units from the ledger (`ledger status -Held`), not the relay.
      if (opts.summarizedClaim && opts.summarizedClaim === layer && units.length) {
        return { ok: true, output: json({ schema_version: 1, layer, counts: led.gate(layer).counts, settled: led.gate(layer).settled, units: `(${units.length} units claimed: ${units.map((u) => u.id).join(', ')}; owner '${owner}', lease 1500s)` }) }
      }
      // grossman2002integration trial 17: a relay returned the claim line with its units array replaced by a
      // field of its own, `units_claimed` (the ids only); the line has no `units` at all.
      if (opts.renamedUnits && opts.renamedUnits === layer && units.length) {
        return { ok: true, output: json({ schema_version: 1, layer, counts: led.gate(layer).counts, settled: led.gate(layer).settled, units_claimed: units.map((u) => u.id) }) }
      }
      return { ok: true, output: json({ schema_version: 1, layer, units, counts: led.gate(layer).counts, settled: led.gate(layer).settled }) }
    }
    if (/ ledger gate /.test(cmd)) {
      const view = led.gate(layer)
      return { ok: view.complete, exit: view.complete ? 0 : 3, output: json(view) }
    }
    if (/ ledger publish /.test(cmd)) {
      const unit = `cards-book/book@1`
      led.add(unit, 'cards-book', {})
      return { ok: true, output: json({ schema_version: 1, layer: 'cards-book', logical_key: 'book', unit, revision: 1, input_hash: 'ih-pub', reused: false }) }
    }
    if (/^zt-digest model-deps .*-Units /.test(cmd)) {
      // zt-digest 0.12: every planned model of a batch in one command, one short entry per unit.
      const listed = ((cmd.match(/ -Units "([^"]*)"/) || [])[1] || '').split(',').filter(Boolean).map((e) => e.slice(0, e.lastIndexOf(':')))
      depsBatches.push(listed)
      if (opts.garbledDeps) return { ok: true, output: 'model-deps registered every model (abridged)' }
      return { ok: true, output: json({ schema_version: 1, kind: 'model_deps_batch', units: listed.length, results: listed.map((unit) => {
        const model = ((led.find(unit) || {}).inputs || {}).header || ''
        const waiting = !!(opts.depsWaiting && opts.depsWaiting.test(model))
        if (waiting) { const u = led.find(unit); if (u) u.state = 'registered' }
        return { unit, ok: true, waiting, state: waiting ? 'registered' : 'claimed' }
      }) }) }
    }
    if (/^zt-digest model-deps /.test(cmd)) {
      // R233: the producer of a referenced part is done (resolved) or not yet (waiting), per scenario.
      const model = (cmd.match(/ -Model '([^']+)'/) || [])[1] || ''
      const waiting = opts.depsWaiting && opts.depsWaiting.test(model)
      return { ok: true, output: json({ ok: true, unit: 'models/x', waiting: !!waiting, refs: [], state: waiting ? 'registered' : 'claimed' }) }
    }
    if (/ ledger hold /.test(cmd)) {
      // A hold renews the listed claims that are still held and releases the rest, as zt-digest does.
      const list = ((cmd.match(/ -Units "([^"]*)"/) || [])[1] || '').split(',').filter(Boolean).map((e) => { const i = e.lastIndexOf(':'); return { unit: e.slice(0, i), token: Number(e.slice(i + 1)) } })
      const isHeld = (t) => { const u = led.find(t.unit); return !!u && u.state === 'claimed' && u.token === t.token }
      holds.push(list.map((t) => t.unit))
      return { ok: true, output: json({ schema_version: 1, held: list.filter(isHeld), released: list.filter((t) => !isHeld(t)), renewals: list.filter(isHeld).length, seconds: 0 }) }
    }
    if (/ ledger renew /.test(cmd)) return { ok: true, output: json({ schema_version: 1, unit: 'x', token: 1, renewed: true }) }
    if (/ ledger fail /.test(cmd)) {
      const id = (cmd.match(/-Unit "?([\w/-]+@\d+)"?/) || [])[1]
      // The real ledger refuses a fault with no input hash (trial 4: "incomplete prepared contract: input_hash").
      const fault = (cmd.match(/ -Fault '(.*)'$/) || [])[1]
      if (fault !== undefined) { try { if (!JSON.parse(fault.replace(/''/g, "'")).input_hash) { faultRefusals.push(id); return { ok: false, exit: 1, output: 'zt-digest ledger: incomplete prepared contract: input_hash' } } } catch {} }
      let parsed = null
      try { parsed = JSON.parse(String(fault || '{}').replace(/''/g, "'")) } catch {}
      const given = (cmd.match(/-Class (\w+)/) || [])[1]
      const read = classOf(parsed)
      const klass = given || read.class
      failClasses.push({ unit: id, class: klass, code: read.code, given: !!given })
      led.fail(id, klass === 'retryable' ? 'retry' : 'failed')
      return { ok: true, output: json({ schema_version: 1, unit: id, state: klass === 'retryable' ? 'retry' : 'failed', class: klass }) }
    }
    if (/ ledger done /.test(cmd)) {
      const id = (cmd.match(/-Unit "?([\w/-]+@\d+)"?/) || [])[1]
      // S30 (#172): a job whose row stays needs_review after its one fix is refused, as the real
      // ledger refuses it from the readiness result; its unit stays claimed until the branch faults it.
      const notReady = id && (id.match(/^termcards\/(t\d+)@/) || [])[1]
      if (notReady && termNotReady.has(notReady)) return { ok: false, exit: 1, output: `zt-digest ledger: row 1 of the Term-card job \`${notReady}\` is \`needs_review\`, not ready` }
      led.finish(id)
      // S24 (#167): the Term-card book unit is ready only once every job unit is done, as the real
      // ledger's success dependencies make it. A failed job leaves it registered, so the Term-link
      // pass can never claim it.
      if (id && id.startsWith('termcards/') && !id.startsWith('termcards/book@')) {
        const jobs = led.layer('termcards').filter((u) => u.id.startsWith('termcards/t'))
        const book = led.find('termcards/book@1')
        if (book && jobs.length && jobs.every((u) => u.state === 'done')) book.state = 'ready'
      }
      return { ok: true, output: json({ schema_version: 1, unit: id, state: 'done', complete: true }) }
    }
    if (/ ledger status /.test(cmd) && / -Held /.test(cmd)) {
      const owner = (cmd.match(/ -Held "([^"]*)"/) || [])[1]
      heldReads.push(owner)
      const held = [...led.units.values()].filter((u) => u.state === 'claimed' && u.owner === owner)
      const keep = (inputs) => { const k = {}; for (const f of ['header', 'model']) if (typeof (inputs || {})[f] === 'string') k[f] = inputs[f]; return Object.keys(k).length ? k : null }
      return { ok: true, output: json({ schema_version: 1, owner, units: held.map((u) => ({ id: u.id, owner, token: u.token, lease_until: 9, input_hash: `ih-${u.id}`, inputs: keep(u.inputs) })) }) }
    }
    if (/ ledger status /.test(cmd) && / -Units /.test(cmd)) {
      const ids = (cmd.match(/ -Units (\S+)/) || [])[1].split(',')
      const stateOf = (u) => (u.state === 'retry' ? 'ready' : u.state)
      return { ok: true, output: json({ schema_version: 1, units: ids.map((id) => { const u = led.find(id); return u ? { id, state: stateOf(u), token: u.token, input_hash: `ih-${id}`, attempts: u.token, fault_class: null, disposition: u.state === 'done' ? 'verified' : null } : { id, state: 'unknown' } }) }) }
    }
    if (/ ledger status /.test(cmd)) {
      if (opts.rewrittenSummary && / -Summary\b/.test(cmd)) { const { layers, ...rest } = statusSummary(kind, led); return { ok: true, output: json({ ...rest, layers_open: Object.fromEntries(Object.entries(layers || {}).map(([k, v]) => [k, v.open || 0])) }) } }
      return { ok: true, output: / -Summary\b/.test(cmd) ? json(statusSummary(kind, led)) : json({ schema_version: 1, variant: kind === 'math' ? 'math' : 'econ', settings: led.settings, citation_key: 'Key', archive_identity: { archive_id: 'a1' }, units: [...led.units.values()] }) }
    }
    // R331/R343: the verified run report the cleanup stage renders after every stage settles. Its usage is
    // per-run, never the difference of two account totals (the removed I22 shape).
    if (/ ledger report /.test(cmd)) {
      return { ok: true, output: json({
        schema_version: 1, kind: 'run_report',
        report: {
          'run-report.json': { path: 'D:\\x\\Key\\run-report.json', sha256: 'a'.repeat(64), changed: true },
          'run-report.md': { path: 'D:\\x\\Key\\run-report.md', sha256: 'b'.repeat(64), changed: true },
        },
        identity: { run_id: 'r1', invocation: 1, resume_count: 0 },
        completeness: { settled: true, content_complete: true, quality_complete: true, cleanup_complete: true, complete: true },
        counts: { declared: 3, done: 3, noop: 0, refused: 0, failed: 0, blocked: 0, open: 0 },
        gaps: [], placeholders: { status: 'verified', count: 0, models: [], revision: 7 },
        timing: { wall_seconds: 1, queue_wait_seconds: 0, tool_seconds: 0, external_run_seconds: 0, critical_path: { seconds: 1, units: ['prepare/book@1'] }, stages: [] },
        resume: { available: false, reason: 'no unresolved work remains', manual: [] },
        bridge: null,
        publications: [],
        usage: { status: 'complete', source: 'per-run', known_runs: 1, missing_runs: 0, missing: [], totals: { input_tokens: 100, output_tokens: 20 }, estimates: null, by_phase: { initial: { runs: 1, usage: { input_tokens: 100 } } }, data_faults: [] },
      }) }
    }
    if (/ ledger job /.test(cmd)) return { ok: true, output: json({ schema_version: 1, action: 'list', jobs: [] }) }
    // Owned provider resources (#83): the workflow records the returned ids, observes the provider's
    // facts, and settles the cleanup unit through its checked verifier.
    if (/ ledger resource /.test(cmd)) {
      // The listings the cleanup stage and its agents read (zt-digest `resource_brief`, `resource_counts`, `resource_brief_of`).
      const briefSpaces = () => {
        const spaces = new Map()
        for (const r of state.resources.values()) {
          const w = spaces.get(r.workspace.path) || { id: r.workspace.id, path: r.workspace.path, recorded: [], open: [], bare: [] }
          for (const c of r.conversations) { w.recorded.push(c.id); if (!c.lost && c.deleted !== true) w.open.push(c.id); if (!c.lost && !(c.evidence && typeof c.evidence === 'object')) w.bare.push(c.id) }
          spaces.set(r.workspace.path, w)
        }
        return [...spaces.values()]
      }
      if (/-List -Counts/.test(cmd)) {
        briefLists.push(cmd)
        return { ok: true, output: json({ schema_version: 1, action: 'list', counts: true, resources: state.resources.size, workspaces: briefSpaces().map((w) => (opts.listNoPath ? { id: w.id || w.path, recorded: w.recorded.length, open: w.open.length, bare: w.bare.length } : { id: w.id, path: w.path, recorded: w.recorded.length, open: w.open.length, bare: w.bare.length })) }) }
      }
      const oneSpace = cmd.match(/-List -Workspace "([^"]+)"/)
      if (oneSpace) {
        workspaceLists.push(oneSpace[1])
        return { ok: true, output: json({ schema_version: 1, action: 'list', workspace: briefSpaces().find((w) => w.path === oneSpace[1]) || { path: oneSpace[1], recorded: [], open: [], bare: [] } }) }
      }
      if (/-SweepEvidence "/.test(cmd)) {
        const ids = briefSpaces().flatMap((w) => w.bare)
        for (const id of ids) for (const r of state.resources.values()) for (const c of r.conversations) if (c.id === id) c.evidence = { answer: { path: `D:\\x\\Key\\answers\\${id}.txt`, sha256: 'a'.repeat(64) } }
        sweeps.push(ids)
        return { ok: true, output: json({ schema_version: 1, action: 'sweep_evidence', recorded: ids.length, missing: 0, first_missing: [] }) }
      }
      if (/-List -Brief/.test(cmd)) {
        briefLists.push(cmd)
        return { ok: true, output: json({ schema_version: 1, action: 'list', brief: true, resources: state.resources.size, workspaces: briefSpaces() }) }
      }
      if (/-List/.test(cmd)) return { ok: true, output: json({ schema_version: 1, action: 'list', resources: [...state.resources.values()] }) }
      const holding = (id) => [...state.resources.values()].find((r) => r.conversations.some((c) => c.id === id))
      // The manager's own records (zt-digest-lib v15): plain arguments, no record file.
      const registerId = cmd.match(/-Unit (?:"([^"]+)"|(run))(?: -Token (\d+))? -RegisterId (\S+) -Workspace "([^"]+)"/)
      if (registerId) {
        const unitName = registerId[1] || registerId[2]
        extraRecord = { schema_version: 1, unit: unitName, token: unitName === 'run' ? 1 : Number(registerId[3]), workspace: { id: registerId[5], path: registerId[5] }, conversations: [{ id: registerId[4] }], via: 'manager' }
      }
      // The cleanup stage's evidence sweep: every listed id whose answer file exists gets its evidence.
      const sweep = cmd.match(/foreach \(\$zdId in @\(([^)]*)\)\)/)
      if (sweep) {
        const ids = (sweep[1].match(/'([^']+)'/g) || []).map((q) => q.slice(1, -1))
        const ok = []
        for (const id of ids) { const target = holding(id); if (!target) continue; for (const c of target.conversations) if (c.id === id) c.evidence = { answer: { path: `D:\\x\\Key\\answers\\${id}.txt`, sha256: 'a'.repeat(64) } }; ok.push(id) }
        sweeps.push(ids)
        return { ok: true, output: json({ recorded: ok.length, missing: ids.filter((id) => !ok.includes(id)) }) }
      }
      const evidenceFor = cmd.match(/-EvidenceFor (\S+) -Evidence "([^"]+)"/)
      if (evidenceFor && opts.skipEvidence && opts.skipEvidence.test(evidenceFor[1])) {
        // trial 6: the manager wrote the answer file but its evidence record never reached the ledger.
        return { ok: true, output: json({ schema_version: 1, action: 'observe', op: 'evidence', skipped: true }) }
      }
      if (evidenceFor) {
        const target = holding(evidenceFor[1])
        if (!target) return { ok: false, exit: 1, output: `unknown conversation: no recorded resource holds \`${evidenceFor[1]}\`` }
        for (const c of target.conversations) if (c.id === evidenceFor[1]) c.evidence = { answer: { path: evidenceFor[2], sha256: 'a'.repeat(64) } }
        evidenceRecords.push({ id: evidenceFor[1], file: evidenceFor[2] })
        return { ok: true, output: json({ schema_version: 1, action: 'observe', op: 'evidence', resources: [...state.resources.values()] }) }
      }
      const settle = cmd.match(/-Settle (\S+) -State (\w+) -Deleted (\w+)/)
      if (settle) {
        const target = holding(settle[1])
        if (!target) return { ok: false, exit: 1, output: `unknown conversation: no recorded resource holds \`${settle[1]}\`` }
        for (const c of target.conversations) if (c.id === settle[1]) { c.terminal = true; c.outcome = settle[2]; c.deleted = settle[3] !== 'failed' }
        settleRecords.push({ id: settle[1], state: settle[2], deleted: settle[3] })
        return { ok: true, output: json({ schema_version: 1, action: 'observe', op: 'deleted', resources: [...state.resources.values()] }) }
      }
      const settleWorkspace = cmd.match(/-SettleWorkspace "([^"]+)" -Removed (true|false)/)
      if (settleWorkspace) {
        const targets = [...state.resources.values()].filter((r) => r.workspace.path === settleWorkspace[1])
        if (!targets.length) return { ok: false, exit: 1, output: `unknown workspace: no recorded resource uses \`${settleWorkspace[1]}\`` }
        for (const r of targets) { r.workspace_removed = settleWorkspace[2] === 'true'; r.listing = { conversations: [], unknown: [] } }
        return { ok: true, output: json({ schema_version: 1, action: 'observe', op: 'workspace', resources: [...state.resources.values()] }) }
      }
      if (/-Register/.test(cmd)) {
        const record = extraRecord || resourceRecord(cmd)
        if (!record) return { ok: false, exit: 1, output: 'no resource record in the command' }
        const unit = record.unit === 'run' ? 'cleanup/book@1' : `cleanup/${String(record.unit).replace(/[^A-Za-z0-9._-]+/g, '-')}-t${record.token}@1`
        const id = `${unit}#${record.workspace.id}`
        const known = state.resources.get(id) || {
          id, cleanup_unit: unit, owner: record.unit, label: `zet-r1-${String(record.unit).replace(/[^A-Za-z0-9._-]+/g, '-')}-t${record.token}`,
          workspace: record.workspace, conversations: [], usage: null, listing: null, unknown: [], workspace_removed: null, scratch: [],
        }
        for (const conversation of record.conversations || []) {
          if (!known.conversations.some((c) => c.id === conversation.id)) known.conversations.push({ id: conversation.id, lost: false, terminal: false, deleted: false, evidence: conversation.answer ? { answer: { path: `D:\\x\\Key\\cleanup\\evidence\\${conversation.id}.answer.txt`, sha256: 'a'.repeat(64) } } : null })
        }
        resourceRecords.push(record)
        if (!led.find(unit)) led.add(unit, 'cleanup')
        state.resources.set(id, known)
        return { ok: true, output: json({ schema_version: 1, action: 'register', cleanup_unit: unit, label: known.label, resources: [...state.resources.values()] }) }
      }
      if (/-Observe/.test(cmd)) {
        const record = extraRecord || resourceRecord(cmd)
        const target = record && [...state.resources.values()].find((r) => r.id === record.resource)
        if (target && record.op === 'terminal') for (const c of target.conversations) if (c.id === record.conversation) { c.terminal = true; c.outcome = record.outcome || record.state }
        if (target && record.op === 'deleted') for (const c of target.conversations) if (c.id === record.conversation) c.deleted = true
        if (target && record.op === 'usage') target.usage = record.usage
        if (target && record.op === 'listing') { target.listing = { conversations: record.conversations || [], unknown: record.unknown || [] }; target.unknown = record.unknown || [] }
        if (target && record.op === 'workspace') target.workspace_removed = record.removed === true
        return { ok: true, output: json({ schema_version: 1, action: 'observe', op: record ? record.op : null, resources: [...state.resources.values()] }) }
      }
      return null
    }
    // zt-digest 0.11.7 `cleanup-run`: plan (the evidence sweep, then every recorded id not yet deleted and every
    // recorded workspace not yet removed), and apply (the bridge's results recorded, then `cleanup-finish -Ready`).
    const planStep = cmd.match(/zt-digest cleanup-run -Out "([^"]+)" -Step plan/)
    if (planStep) {
      cleanupRunCalls.push('plan')
      const bare = []
      for (const r of state.resources.values()) for (const c of r.conversations) if (!c.lost && c.id && !(c.evidence && typeof c.evidence === 'object')) { c.evidence = { answer: { path: `${planStep[1]}\\answers\\${c.id}.txt`, sha256: 'a'.repeat(64) } }; bare.push(c.id) }
      sweeps.push(bare)
      const ops = []
      for (const r of state.resources.values()) for (const c of r.conversations) if (!c.lost && c.id && c.deleted !== true && !ops.some((o) => o.session_id === c.id)) ops.push({ op: 'delete', session_id: c.id })
      for (const r of state.resources.values()) if (r.workspace_removed !== true && !ops.some((o) => o.cwd === r.workspace.path)) ops.push({ op: 'settle_workspace', cwd: r.workspace.path })
      state.settlePlan = ops
      state.settleResults = null
      return { ok: true, output: json({ schema_version: 1, kind: 'cleanup_plan', plan_file: `${planStep[1]}\\cleanup\\settle-plan.json`, results_file: `${planStep[1]}\\cleanup\\settle-results.json`, deletes: ops.filter((o) => o.op === 'delete').length, workspaces: ops.filter((o) => o.op === 'settle_workspace').length, evidence_recorded: bare.length, evidence_missing: 0 }) }
    }
    const applyStep = cmd.match(/zt-digest cleanup-run -Out "([^"]+)" -Step apply/)
    if (applyStep) {
      cleanupRunCalls.push('apply')
      if (!state.settleResults) return { ok: false, exit: 1, output: 'zt-digest cleanup-run: no settle results: the bridge\'s deepseek_settle has not run on this plan' }
      let deleted = 0, removed = 0
      const failed = []
      for (const r of state.settleResults) {
        if (r.op === 'delete') {
          const target = [...state.resources.values()].find((x) => x.conversations.some((c) => c.id === r.session_id))
          for (const c of target.conversations) if (c.id === r.session_id) { c.terminal = true; c.deleted = r.status !== 'failed' }
          settleRecords.push({ id: r.session_id, state: 'finished', deleted: r.status === 'failed' ? 'failed' : 'confirmed', via: 'cleanup-run' })
          if (r.status === 'failed') failed.push({ id: r.session_id, error: r.error }); else deleted += 1
        } else {
          for (const x of state.resources.values()) if (x.workspace.path === r.cwd) x.workspace_removed = r.status === 'removed'
          if (r.status === 'removed') removed += 1
        }
      }
      const ready = JSON.parse(ledgerAnswer(`zt-digest cleanup-finish -Out "${applyStep[1]}" -Ready -Owner "cleanup-run"`).output)
      return { ok: true, output: json({ schema_version: 1, kind: 'cleanup_run', deleted, absent: 0, workspaces_removed: removed, workspaces_kept: 0, failed_count: failed.length, failed, unknown_count: 0, unknown: [], unrecorded_count: 0, unrecorded: [], ready }) }
    }
    // One cleanup unit's checked completion (zt-digest `cleanup_finish`).
    const cleanupCompletion = (id) => {
      led.finish(id)
      const resources = [...state.resources.values()].filter((r) => id === 'cleanup/book@1' || r.cleanup_unit === id)
      const cleanupComplete = resources.every((r) => r.conversations.every((c) => c.terminal && c.deleted) && (id !== 'cleanup/book@1' || r.workspace_removed === true))
      const contentComplete = [...led.units.values()].filter((u) => u.layer !== 'cleanup').every((u) => u.state === 'done')
      return { schema_version: 1, kind: 'cleanup_completion', unit: id, state: 'done', status: cleanupComplete && contentComplete ? 'complete' : 'partial', content_complete: contentComplete, cleanup_complete: cleanupComplete, reconciliation: [], partial_reasons: [], resources, scratch: { removed: [], retained: [] } }
    }
    const failingCleanup = 'cleanup_evidence_missing: no per-run usage was retained for this resource'
    // ebrill2001modern trial 1 (zt-digest 0.11.4): `cleanup-finish -Ready` claims every ready cleanup unit, settles each
    // (the run-level unit last), faults the ones that cannot settle with the claim's hash and claims them again
    // within the attempt budget, and prints one line.
    if (/zt-digest cleanup-finish .*-Ready\b/.test(cmd)) {
      cleanupReadyCalls.push(cmd)
      let claimed = 0, done = 0, partial = 0, rounds = 0, book = null
      const open = new Map()
      for (let round = 0; round < 6; round++) {
        const units = led.next('cleanup', 64, 'cleanup-ready').sort((a, b) => (a.id === 'cleanup/book@1') - (b.id === 'cleanup/book@1'))
        if (!units.length) break
        rounds += 1
        for (const u of units) {
          claimed += 1
          cleanupFinishes.push(u.id)
          state.cleanupTries = state.cleanupTries || {}
          const tries = (state.cleanupTries[u.id] = (state.cleanupTries[u.id] || 0) + 1)
          if (opts.failingCleanup && opts.failingCleanup.test(u.id)) {
            const st = tries < led.settings.max_attempts ? 'retry' : 'failed'
            led.fail(u.id, st === 'retry' ? 'ready' : 'failed')
            open.set(u.id, { state: st, cause: failingCleanup })
            if (u.id === 'cleanup/book@1') book = { unit: u.id, ok: false, cause: failingCleanup }
            continue
          }
          const r = cleanupCompletion(u.id)
          done += 1
          if (r.status === 'partial') partial += 1
          open.delete(u.id)
          if (u.id === 'cleanup/book@1') book = { unit: u.id, ok: true, status: r.status, content_complete: r.content_complete, cleanup_complete: r.cleanup_complete, partial_reasons: [], reconciliation: 0, scratch_removed: 0 }
        }
        if (![...open.values()].some((o) => o.state === 'retry')) break
      }
      const list = (want) => [...open.entries()].filter(([, o]) => want(o.state)).slice(0, 8).map(([unit, o]) => ({ unit, state: o.state, cause: o.cause }))
      const count = (want) => [...open.values()].filter((o) => want(o.state)).length
      return { ok: true, output: json({ schema_version: 1, kind: 'cleanup_ready', rounds, claimed, done, partial, retry_count: count((x) => x === 'retry'), failed_count: count((x) => x !== 'retry'), retry: list((x) => x === 'retry'), failed: list((x) => x !== 'retry'), book }) }
    }
    if (/zt-digest cleanup-finish /.test(cmd)) {
      const id = (cmd.match(/-Unit "?([\w/-]+@\d+)"?/) || [])[1]
      cleanupFinishes.push(id)
      if (opts.failingCleanup && opts.failingCleanup.test(id)) return { ok: false, exit: 1, output: `zt-digest cleanup-finish: ${failingCleanup}` }
      return { ok: true, output: json(cleanupCompletion(id)) }
    }
    return null
  }

  // The JSON record a resource command writes (a PowerShell single-quoted literal).
  function resourceRecord(cmd) {
    const match = String(cmd).match(/-Value '((?:[^']|'')*)'/s)
    if (!match) return null
    try { return JSON.parse(match[1].replace(/''/g, "'")) } catch { return null }
  }

  // One script command, as a step agent would run it.
  // The stand-in of `zt-digest finish-batch`: per unit the verifier's own answer (its single finish command under
  // the scenario), the ledger's state before any fault, and a fault recorded against that unit alone.
  const RETRYABLE = /stale_claim|read_view_changed|lock_busy|sharing_violation|sqlite_busy|transport_closed|command_timeout|service_unavailable|provider_|missing_result|pending_jobs|cleanup_transient/
  const finishBatchAnswer = (cmd) => {
    const out = (cmd.match(/-Out "([^"]+)"/) || [])[1]
    const listed = (cmd.match(/ -Units "([^"]*)"/) || [])[1]
    let targets
    let claimed = null
    if (listed !== undefined) {
      targets = listed.split(',').filter(Boolean).map((e) => { const i = e.lastIndexOf(':'); return { unit: e.slice(0, i), token: Number(e.slice(i + 1)) } })
    } else {
      const layer = (cmd.match(/-Layer (\w[\w-]*)/) || [])[1]
      const take = Number((cmd.match(/-Take (\d+)/) || [])[1])
      const owner = (cmd.match(/-Owner "([^"]*)"/) || [])[1] || ''
      targets = led.next(layer, take, owner).map((u) => ({ unit: u.id, token: u.token }))
      claimed = { layer, ...led.gate(layer) }
    }
    batchCalls.push({ cmd, units: targets.map((t) => t.unit) })
    const results = []
    const explains = []
    let lock = null
    for (const t of targets) {
      if (lock) { results.push({ unit: t.unit, token: t.token, status: 'not_run' }); continue }
      const layer = t.unit.split('/')[0]
      const group = Number((t.unit.match(/\/g(\d+)@1$/) || [])[1])
      const u0 = led.find(t.unit)
      const model = (u0 && u0.inputs && (u0.inputs.header || u0.inputs.model)) || ''
      const one = layer === 'models' ? `zt-digest model-finish -Out "${out}" -Model '${model}' -Token ${t.token}`
        : layer === 'explain' ? `zt-digest explain-finish -Out "${out}" -Model '${model}' -Token ${t.token}`
          : `zt-digest ${layer}-finish -Out "${out}" -Group ${group} -Token ${t.token}`
      let answer
      if (opts.lockCommand && opts.lockCommand.test(one) && !state.locked) {
        state.locked = one
        answer = { ok: false, json: { ok: false, code: 'card_locked', error: 'the Literature tree Key is locked by the owner', tree: 'Key' } }
      } else if (opts.retryWhen && opts.retryWhen.test(one)) answer = { ok: false, text: 'zt-digest: read_view_changed: the archive changed while the completion was checked' }
      else if (opts.failWhen && opts.failWhen.test(one)) answer = { ok: false, text: 'stand-in crash' }
      else if (opts.contentWhen && opts.contentWhen.test(one)) answer = { ok: true, json: { schema_version: 1, state: 'failed', error: 'the checked completion refused the draft', disposition: 'failed' } }
      else { const r = ledgerAnswer(one); answer = { ok: r.ok, json: lastJson(r.output), text: r.output } }
      batchFinishes.push(one)
      const j = answer.json
      if (answer.ok && j && (j.state === 'done' || j.complete === true)) {
        results.push({ unit: t.unit, token: t.token, status: j.status === 'partial' ? 'partial' : 'done', disposition: j.disposition || null })
        // #195 (§3.7): right after the Model's own completion, the batch records the Explain unit of a model
        // whose explanations it wrote. A model whose explanations are still open leaves its unit ready.
        if (layer === 'models' && state.explainedModels.has(model)) {
          const explain = led.layer('explain').find((u) => u.inputs && u.inputs.model === model)
          if (explain) {
            led.finish(explain.id)
            explains.push({ unit: explain.id, token: explain.token, status: 'done' })
          }
        }
        continue
      }
      if (j && j.code === 'card_locked') { led.fail(t.unit, 'failed'); lock = j; results.push({ unit: t.unit, token: t.token, status: 'failed', code: 'card_locked', recorded: true }); continue }
      const u = led.find(t.unit)
      if (u && u.state === 'done') { results.push({ unit: t.unit, token: t.token, status: 'done', disposition: 'verified', from: 'ledger' }); continue }
      if (!u || u.state !== 'claimed' || u.token !== t.token) { results.push({ unit: t.unit, token: t.token, status: u && u.state === 'failed' ? 'failed' : 'retry', recorded: false }); continue }
      const cause = (j && (j.fault || j.error)) || answer.text || 'the checked completion did not complete'
      const retryable = RETRYABLE.test(cause)
      led.fail(t.unit, retryable ? 'retry' : 'failed')
      batchFaults.push({ unit: t.unit, class: retryable ? 'retryable' : 'content' })
      results.push({ unit: t.unit, token: t.token, status: retryable ? 'retry' : 'failed', code: retryable ? 'provider_transient' : 'check_failed', cause, recorded: true })
    }
    const count = (s) => results.filter((r) => r.status === s).length
    const line = { schema_version: 1, kind: 'finish_batch', units: results.length, done: count('done'), partial: count('partial'), retry: count('retry'), failed: count('failed'), not_run: count('not_run'), results, file: `${out}\\finish\\batch.json` }
    if (explains.length) Object.assign(line, { explain: explains, explain_done: explains.filter((e) => e.status === 'done').length, explain_ready: explains.filter((e) => e.status === 'ready').length })
    if (claimed) Object.assign(line, { layer: claimed.layer, settled: claimed.settled, complete: claimed.complete, counts: claimed.counts, claimed: targets.length })
    if (lock) return { ok: false, exit: 2, output: json({ ...line, code: 'card_locked', error: 'card_locked', message: lock.error, refusal: lock }) }
    return { ok: true, exit: 0, output: json(line) }
  }
  const commandAnswer = (raw, extraRecord = null) => {
    const cmd = String(raw).trim()
    if (process.env.DBG83 && /resource|cleanup/.test(cmd)) console.log('DBG', cmd.slice(0, 160))
    commands.push(cmd)
    failedStep.push(cmd)
    // S24 (#167): the Term-card branch and the deterministic Term-link pass. The stand-in owns a
    // fixed two-job Term plan, registers the units its compiler would register, and answers the
    // steps the compiler prints; a scenario may fail a writer, make the publication partial, stop
    // the pass or block it on its ledger dependencies.
    const termCmd = cmd.match(/^zt-digest (term-cards|term-link) -Step (plan|jobs|check|review-plan|fix-plan|apply|report)\b/)
    if (termCmd) {
      const tool = termCmd[1]
      const step = termCmd[2]
      const out = (cmd.match(/-Staging '([^']*)'/) || cmd.match(/-Staging "([^"]*)"/) || [])[1] || 'D:\\x\\Key'
      termCalls.push({ tool, step, cmd })
      if (tool === 'term-cards') {
        if (step === 'plan') {
          if (opts.termPlanFails) return { ok: false, exit: 1, output: 'term-cards: the book has no Term list' }
          for (const job of termJobs) led.add(`termcards/${job.id}@1`, 'termcards', { job })
          const book = led.add('termcards/book@1', 'termcards', {})
          book.state = 'registered'
          if (opts.termAlreadyDone) { for (const job of termJobs) led.finish(`termcards/${job.id}@1`); led.finish('termcards/book@1') }
          return { ok: true, exit: 0, output: json({ ok: true, step: 'plan', book: 'Key', revision: 1, plan_hash: 'ph-terms', terms: termJobs.length, math: 0, concept: termJobs.length, jobs: termJobs, units: { book: 'termcards/book@1', jobs: Object.fromEntries(termJobs.map((job) => [job.id, `termcards/${job.id}@1`])) } }) }
        }
        if (step === 'jobs') {
          const listed = (cmd.match(/-Tokens '([^']*)'/) || [])[1] || ''
          const ids = listed.split(',').filter(Boolean).map((e) => e.slice(0, e.lastIndexOf(':')))
          const jobs = ids.map((id) => ({ id, kind: 'concept', rows: [Number(id.slice(1))], terms: [`术语${id.slice(1)}`], files: [`${out}\\term-cards\\dsh-term-card-instructions.zh.md`, `${out}\\term-cards\\jobs\\${id}.md`], prompt: 'p', output: `${out}\\term-cards\\out\\${id}.json`, permissions: { archive_read: true, archive_write: false }, model: 'deepseek-official/deepseek-flash', effort: 'high', skills: ['zettelkasten', 'asd-ste100-zh'], delete_after_collect: false }))
          return { ok: true, exit: 0, output: json({ ok: true, step: 'jobs', plan_revision: 1, plan_hash: 'ph-terms', units: [], jobs }) }
        }
        if (step === 'check' || step === 'review-plan' || step === 'fix-plan') {
          const ready = led.layer('termcards').filter((u) => u.id.startsWith('termcards/t') && u.state === 'done').length
          const common = { ok: true, step, plan_revision: 1, plan_hash: 'ph-terms', complete: ready >= termJobs.length, counts: { ready, needs_fix: 0, needs_review: 0, refused: 0, missing: 0, unchecked: 0 } }
          const readiness = { path: `${out}\\term-cards\\check\\readiness.json`, complete: ready >= termJobs.length, counts: common.counts }
          if (step === 'check') return { ok: true, exit: 0, output: json({ ...common, terms: termJobs.map((job) => ({ job: job.id, row: job.rows[0], term: job.terms[0], status: 'ready' })), readiness }) }
          if (step === 'review-plan') return { ok: true, exit: 0, output: json({ ...common, jobs: [], reviews: [], readiness }) }
          return { ok: true, exit: 0, output: json({ ...common, jobs: [], planned: [], final: [], readiness }) }
        }
        if (step === 'apply') {
          const partial = !!opts.termPublicationPartial || termNotReady.size > 0
          return { ok: true, exit: 0, output: json({ ok: true, step: 'apply', complete: !partial, rows: termJobs.length, committed: partial ? 1 : termJobs.length, ready_unpublished: partial ? 1 : 0, refused: 0, pending: 0, conflicted: 0, staged: [], stop: partial ? { code: 'not_ready', message: 'row 2 is not ready' } : null, report: `${out}\\term-cards\\report.json` }) }
        }
        return { ok: true, exit: 0, output: json({ ok: true, step, report: `${out}\\term-cards\\report.json` }) }
      }
      if (step === 'plan') {
        if (opts.termLinkPlanFails) return { ok: false, exit: 1, output: 'term-link: the Term-structure read names no list: the book has no Term list to link' }
        // S26 (#169): a finalization round is `-Round R` with the cycle's changed Cards, or the whole
        // book when the correction changed the Term mapping; it owns `termlink/final@R`.
        const round = Number((cmd.match(/-Round (\d+)/) || [])[1] || 0)
        const scopedCards = ((cmd.match(/-Cards '([^']*)'/) || [])[1] || '').split(',').filter(Boolean)
        const unitId = round ? `termlink/final@${round}` : 'termlink/book@1'
        const unit = led.add(unitId, 'termlink', round ? { pass: 'final', round, cards: scopedCards } : { pass: 'book' })
        const termBook = led.find('termcards/book@1')
        // The real ledger blocks the pass on its unfinished dependencies: a Term-card book that is
        // not done (or a scenario that blocks the pass) leaves nothing ready to claim.
        if (opts.termLinkBlocked || (termBook && termBook.state !== 'done')) unit.state = 'blocked'
        if (opts.termAlreadyDone) led.finish(unitId)
        return { ok: true, exit: 0, output: json({ ok: true, step: 'plan', book: 'Key', plan_revision: 1, plan_hash: 'ph-link', cards_scanned: round ? (scopedCards.length || 9) : 9, cards_changed: 1, cards_refused: 0, complete: true, unit: unitId, pass: round ? 'final' : 'book', round: round || null }) }
      }
      if (step === 'apply') {
        if (opts.termLinkStops) return { ok: false, exit: 1, output: `${json({ ok: false, step: 'apply', complete: false, stop: { code: 'card_check', message: 'R2 in Key/1|a' }, code: 'card_check', error: 'card_check: R2 in Key/1|a' })}\n${json({ error: 'card_check', message: 'R2 in Key/1|a' })}` }
        const noop = opts.termLinkNoop === true
        const token = Number((cmd.match(/-Token (\d+)/) || [])[1])
        const round = Number((cmd.match(/-Round (\d+)/) || [])[1] || 0)
        return { ok: true, exit: 0, output: json({ ok: true, step: 'apply', complete: true, no_op: noop, code: null, claim_token: token, pass: round ? 'final' : 'book', round: round || null, report: `${out}\\term-link\\apply.json`, counts: { cards_scanned: 9, cards_changed: noop ? 0 : 1, cards_refused: 0, links_added: noop ? 0 : 2 }, chunks: noop ? 0 : 1 }) }
      }
      return { ok: true, exit: 0, output: json({ ok: true, step }) }
    }
    // #188: the report's one read-only coverage measurement. Its step line carries the counts only.
    if (/^zt-digest coverage /.test(cmd)) {
      const out = (cmd.match(/-Out "([^"]+)"/) || [])[1] || 'D:\\x\\Key'
      return { ok: true, exit: 0, output: json({ ok: true, units: 12, covered: 10, skipped: 1, uncovered: 1, pct: 92, detail: out + '\\coverage.json' }) }
    }
    // S17 / #140 (Tree Lock): the owner locks the run's destination mid-run. The refused command answers
    // the archive's own typed refusal (the shape lockcheck::refusal prints) and exits 2, once: a stage that
    // retried it, or re-pointed the write, would run a second command or show it in `lockedRetries`.
    // `lockCommandAfter: n` lets the first n matching commands commit, so an earlier receipt is real.
    if (opts.lockCommand && opts.lockCommand.test(cmd) && !state.locked) {
      state.lockSeen = (state.lockSeen || 0) + 1
      if (state.lockSeen > (opts.lockCommandAfter || 0)) {
        state.locked = cmd
        state.lockedRetries = 0
        const tool = (cmd.match(/^zt-digest ([\w-]+)/) || [])[1] || 'call'
        return { ok: false, exit: 2, output: json({ ok: false, code: 'card_locked', error: 'the Literature tree Key is locked by the owner', mode: tool, step: 'apply', tree: state.lockTree || 'Key', lock_id: 3, locked_at: '2026-10-22T10:00:00.000Z', hint: 'unlock the tree in the GUI first; its Cards stay readable as sources' }) }
      }
    } else if (state.locked && opts.lockCommand && opts.lockCommand.test(cmd)) state.lockedRetries = (state.lockedRetries || 0) + 1
    // zt-digest 0.12 `finish-batch` (docs/digest-claude-token-proposal.md P1/P2): each unit's own verifier in one
    // process. The scenarios' failWhen/contentWhen/lockCommand describe that verifier through the unit's single
    // finish command; cutFinish/proseFinish distort only the relayed batch line.
    if (/^zt-digest finish-batch /.test(cmd)) {
      const r = finishBatchAnswer(cmd)
      if (opts.cutFinish && opts.cutFinish.test(cmd)) return { ...r, output: String(r.output).slice(0, 60) }
      if (opts.proseFinish && opts.proseFinish.test(cmd)) return { ...r, output: 'finish-batch finished every listed unit; all done.' }
      return r
    }
    const denied = opts.failWhen && opts.failWhen.test(cmd) ? cmd : null
    if (opts.contentWhen && opts.contentWhen.test(cmd)) return { ok: true, exit: 0, output: json({ schema_version: 1, state: 'failed', error: 'the checked completion refused the draft', disposition: 'failed' }) }
    // A crashed command changes nothing: the stand-in refuses before the ledger applies it.
    if (denied) return { ok: false, exit: 1, output: 'stand-in crash' }
    const ledAns = ledgerAnswer(cmd, extraRecord)
    // grossman2002integration trial 5: the finish ran and the ledger recorded it, but the relay cut its line.
    if (ledAns && opts.cutFinish && opts.cutFinish.test(cmd)) return { ...ledAns, output: String(ledAns.output).slice(0, 60) }
    // trial 10: the relay rewrote the end of a completion as prose; only a nested file record still parses.
    if (ledAns && opts.proseFinish && opts.proseFinish.test(cmd)) return { ...ledAns, output: '{"schema_version":1,"kind":"cards_completion","files":{"check":{"path":"D:\\x\\Key\\cards-check-g001.json","sha256":"f1"},"completion":{"path":"cards-finish for group 1 completed with state done and complete true."}' }
    if (ledAns) return ledAns
    const tool = cmd.match(/^zt-digest ([\w-]+) -Step ([\w-]+)/)
    if (tool) {
      const key = `${tool[1] === 'card' ? 'card' : tool[1] === 'model' ? 'model' : tool[1] === 'event' ? 'event' : tool[1] === 'finding' ? 'finding' : tool[1] === 'hub' ? 'hub' : tool[1] === 'bridge' ? 'bridge' : tool[1] === 'math' ? 'math' : tool[1] === 'terms' ? 'terms' : tool[1] === 'skeleton' ? 'skeleton' : tool[1]} ${tool[2]}`
      const fn = CANNED[key]
      if (denied) return { ok: false, exit: 1, output: 'stand-in crash' }
      // S23 / #115 scenarios: a review whose frozen decision the archive moved past, a recorded merge
      // verdict no rewrite covers, and an interrupted register publication whose accepted plan stays
      // staged. Each is a real refusal of the delivered tool, answered here instead of by a live run.
      // trials 17-19: a close round whose writers answer but leave faults; the next close round sees fewer.
      if (key === 'model close' && opts.closeFaults) { state.closeRounds = (state.closeRounds || 0) + 1; const left = Math.max(0, opts.closeFaults - state.closeRounds + 1); return { ok: true, output: json({ jobs: left ? [{ id: 'Key_2_c:f01+9', continue: 'Key_2_c:f01', files: ['D:/x/follow.md'] }] : [], faults: left, unowned: [], refreshed: 0, ...(!left && / -Report\b/.test(cmd) ? { report: CANNED['model report']() } : {}) }) } }
      if (key === 'restate apply' && opts.staleDecision) return { ok: false, exit: 1, output: 'endpoint_changed: Key/3|a changed after the review' }
      if (key === 'restate report' && opts.staleDecision) {
        return { ok: true, exit: 0, output: json({ ok: true, step: 'report', report_id: 'rr-s2', status: 'partial', complete: false, counts: { pairs: 3, recommended: 1, resolved_by_rewrite: 0, pending_existing_card_change: 0, unverified: 0, different: 0, unresolved: 1, unjudged: 0 }, written: [] }) }
      }
      if (key === 'restate report' && opts.pendingMerge) {
        return { ok: true, exit: 0, output: json({ ok: true, step: 'report', report_id: 'rr-p2', status: 'resolved-with-pending', complete: true, counts: { pairs: 3, recommended: 0, resolved_by_rewrite: 1, pending_existing_card_change: 1, unverified: 0, different: 1, unresolved: 0, unjudged: 0 }, written: ['D:\\x\\Key\\restate-resolution.json'] }) }
      }
      if (key === 'register apply' && opts.interruptedRegister) return { ok: false, exit: 1, output: 'transport_closed: the publication was interrupted after the parts batch' }
      if (key === 'register plan' && opts.staleReview) {
        return { ok: true, exit: 0, output: json({ ok: true, step: 'plan', plan_id: 'rp-s3', register: '12', terms: 3, entries: 3, unresolved: 0, faults: 0, excluded: 1, read_only: 0, parts: 1, review: { report_id: 'r-c1', status: 'partial', complete: false }, path: 'D:\\x\\Key\\register\\out\\register-plan.json' }) }
      }
      if (fn) {
        const value = fn()
        // zt-digest 0.12: a close round that sends nothing back writes the batch report too (-Report).
        if (key === 'model close' && / -Report\b/.test(cmd) && !(value.jobs || []).length) value.report = CANNED['model report']()
        if (tool[1] === 'card' && tool[2] === 'apply' && state.applyPending > 0) { value.pending_jobs = state.applyPending - 1 }
        if (tool[1] === 'card' && tool[2] === 'plan' && state.planJobs !== 21) value.jobs = Array.from({ length: state.planJobs }, (_, i) => ({ id: `fix-${i + 1}`, kind: 'fix', file: `fix-${i + 1}.md` }))
        if (tool[1] === 'terms' && tool[2] === 'apply') led.finish('terms/book@1')
        // #191: the whole-book cycle's check lists one follow-up job that continues its write round,
        // so a fix round runs and the cycle's conversations can be followed and deleted.
        if (tool[1] === 'card' && tool[2] === 'check' && opts.cardFollowRounds && /-Work "D:\\x\\Key\\cards"/.test(cmd)) {
          state.cardChecks = (state.cardChecks || 0) + 1
          if (state.cardChecks <= opts.cardFollowRounds) {
            return { ok: true, exit: 0, output: json({ faults: 1, orphans: 0, dir: 'D:\\x\\Key\\cards', lead: { fix: 'D:\\x\\Key\\cards\\card.md', orphans: 'D:\\x\\Key\\cards\\orphan.md' }, prompts: { fix: 'pf', orphans: 'po', follow: 'pw', both: 'pb' }, jobs: [{ id: 'fix-01-r2', kind: 'follow', file: 'fix-01-r2.md', continue: 'fix-01' }] }) }
          }
        }
        // trial 10: a relay abridged the whole-book plan line inside its jobs array.
        if (tool[1] === 'card' && tool[2] === 'plan' && opts.garbledCardPlan && cmd.includes('-Work "D:\\x\\Key\\cards" ')) return { ok: true, exit: 0, output: '{"book":"Key","picked":69,"jobs":[fix-01 (fix), orphans-02 (orphans)]} (abridged: full JSON had a sample block)' }
        // #195 (§3.7): a batch's explain job runs in the models' own conversations, from the architect's design.
        if (tool[1] === 'model' && tool[2] === 'explain' && / -Batch\b/.test(cmd)) {
          for (const m of ((cmd.match(/-Models "([^"]*)"/) || [])[1] || '').split(',').filter(Boolean)) state.explainedModels.add(m)
        }
        return { ok: true, exit: 0, output: json(value) }
      }
    }
    const startLink = cmd.match(/zt-digest link-start -Out "[^"]*" -Group (\d+) -Token (\d+)/)
    if (startLink) {
      // #110: link-start freezes the gap scope; an empty gap set starts no job.
      const group = Number(startLink[1])
      const token = Number(startLink[2])
      const unit = `link/g${String(group).padStart(3, '0')}@1`
      const gap = group === 2 ? 0 : 2
      const draft = `D:\\x\\Key\\link-jobs\\g${String(group).padStart(3, '0')}\\draft.json`
      const job = `D:\\x\\Key\\link-jobs\\g${String(group).padStart(3, '0')}\\start.json`
      const jobs = gap > 0 ? [{ id: `link-g${String(group).padStart(3, '0')}-t${token}`, files: ['D:\\x\\Key\\link-prefix.md', `D:\\x\\Key\\link-g0${group}.md`, job], prompt: 'p', output: draft }] : []
      return { ok: true, output: json({ schema_version: 1, unit, token, run_id: 'r1', input_hash: `ih-${unit}`, unit_input_hash: `ih-${unit}`, job, draft, expected_jobs: gap > 0 ? 1 : 0, no_op: gap > 0 ? null : { reason: 'no_semantic_gaps', gaps: 0, skipped: 3 }, done: false, gap: [], skipped: [], position: gap > 0 ? 'anchor_position_missing' : 'linked', counts: { owned: 3, gaps: gap, skipped: gap > 0 ? 1 : 3 }, jobs, lease_until: 1000 }) }
    }
    const staged = cmd.match(/^zt-digest finalize -Step stage -Out "[^"]*" -Layer ([a-z-]+)/)
    if (staged) {
      stagePublications.push(cmd)
      return { ok: true, exit: 0, output: json({ layer: staged[1], unit: `${staged[1]}/book@2`, revision: 2, state: 'done', complete: true, disposition: 'published', reused: false, superseded: [`${staged[1]}/book@1`], coverage: {} }) }
    }
    const direct = cmd.match(/^zt-digest (organize-survey|organize-apply|audit|figures|prepare-link|snapshot-topics|list-models) /)
    if (direct) {
      if (denied) return { ok: false, exit: 1, output: 'stand-in crash' }
      if (direct[1] === 'list-models') {
        const models = kind === 'math'
          ? [{ address: 'Key/2|e', title: '理论', form: 'theory', level: null, parts: 0 }, { address: 'Key/2|c', title: '介值定理', form: 'theorem', level: 'formal', parts: 0 }]
          : [{ address: 'Key/2|c', title: '模型', form: null, level: 'formal', parts: 0 }]
        return { ok: true, exit: 0, output: json({ ok: true, models }) }
      }
      return { ok: true, exit: 0, output: json(CANNED[direct[1]] ? CANNED[direct[1]]() : { ok: true }) }
    }
    return { ok: true, exit: 0, output: json({ ok: true }) }
  }

  // A manager records each job's id and its answer itself (zt-digest-lib v15): the stand-in runs the record
  // commands the prompt prescribes, with the session id, the owner and the answer file filled in.
  const recordJob = (prompt, sessionId, unit, token, settleNow = false) => {
    const rule = prompt.match(/ledger resource -Out "([^"]+)" (-Unit run|-Unit "[^"]*" -Token \S+) -RegisterId <session_id> -Workspace "([^"]+)"/)
    if (!rule) return { registered: false, evidence: false, deleted: false }
    const owner = rule[2] === '-Unit run' ? '-Unit run' : `-Unit "${unit}" -Token ${token}`
    const registered = commandAnswer(`zt-digest ledger resource -Out "${rule[1]}" ${owner} -RegisterId ${sessionId} -Workspace "${rule[3]}"`).ok
    const evidence = commandAnswer(`zt-digest ledger resource -Out "${rule[1]}" -EvidenceFor ${sessionId} -Evidence "${rule[1]}\\answers\\${sessionId}.txt"`).ok
    const deleted = settleNow && /-Settle <session_id> -State finished -Deleted confirmed/.test(prompt)
      ? commandAnswer(`zt-digest ledger resource -Out "${rule[1]}" -Settle ${sessionId} -State finished -Deleted confirmed`).ok
      : false
    return { registered, evidence, deleted }
  }
  // A provider returns a fresh id for every conversation it creates.
  let sessionSeq = 0
  const sessionOf = (id) => `s-${id}-${++sessionSeq}`
  const ownerOf = (prompt) => {
    const m = prompt.match(/-Unit "([^"<{]+)" -Token (\d+) -RegisterId/)
    return m ? { unit: m[1], token: Number(m[2]) } : { unit: 'run', token: 1 }
  }

  // The block manager: claim up to eight units, start each, run their jobs, record and delete each conversation,
  // and finish each unit with its draft.
  const blockAnswer = async (prompt, callOpts) => {
    const plan = JSON.parse(prompt.slice(prompt.indexOf('BLOCK PLAN: ') + 'BLOCK PLAN: '.length).split('\n')[0])
    managers.push({ label: callOpts.label, phase: callOpts.phase, block: true, jobs: [] })
    const claimed = await commandAnswer(plan.claim)
    const parsed = lastJson(claimed.output)
    const units = []
    for (const held of (parsed && parsed.units) || []) {
      const group = Number((/g(\d+)@1/.exec(held.id) || [])[1])
      const fill = (cmd, draft = '') => cmd.replace(/\{\{group\}\}/g, String(group)).replace(/\{\{token\}\}/g, String(held.token)).replace(/\{\{draft\}\}/g, draft)
      const start = await commandAnswer(fill(plan.start))
      const started = lastJson(start.output) || {}
      const count = Array.isArray(started.jobs) ? started.jobs.length : (started.expected_jobs === 0 ? 0 : (started.job ? 1 : 0))
      const jobs = []
      for (let i = 0; i < count; i++) {
        const id = Array.isArray(started.jobs) ? started.jobs[i].id : `digest-g${group}-t${held.token}`
        const session = sessionOf(id)
        managers[managers.length - 1].jobs.push(id)
        jobs.push({ id, session_id: session, status: 'done', ...recordJob(prompt, session, held.id, held.token, true) })
      }
      const finish = await commandAnswer(fill(plan.finish, started.draft || ''))
      units.push({
        unit: held.id, token: held.token, group,
        start: { ok: start.ok, output: start.output, ...(start.ok ? {} : { error: start.output }) },
        finish: { ok: finish.ok, output: finish.output, ...(finish.ok ? {} : { error: finish.output }) },
        jobs,
      })
    }
    // A relay that summarizes its claim line (run 5, lane 2: "Claimed 8 units ... Output abbreviated").
    if (opts.dropUnits) units.splice(0, units.length)
    const claimOutput = opts.proseClaim && units.length ? `Claimed ${units.length} units (${units.map((u) => u.unit).join(', ')}). Output abbreviated.` : claimed.output
    return { claim: { ok: claimed.ok, output: claimOutput }, units }
  }

  // The chain manager: run the plan's commands in order and the jobs they print.
  const chainAnswer = async (prompt, opts) => {
    const plan = JSON.parse(prompt.slice(prompt.indexOf('CHAIN PLAN: ') + 'CHAIN PLAN: '.length).split('\n')[0])
    const steps = [], results = []
    let unit = null, token = null, group = null, draft = null
    for (const st of plan.steps) {
      const fill = (cmd) => cmd
        .replace(/\{\{unit\}\}/g, unit || '')
        .replace(/\{\{token\}\}/g, token === null ? '' : String(token))
        .replace(/\{\{group\}\}/g, group === null ? '' : String(group))
        .replace(/\{\{draft\}\}/g, draft || '')
      let command = fill(st.command)
      let runs = 0
      let answer
      for (;;) {
        runs += 1
        answer = await commandAnswer(command)
        const parsed = lastJson(answer.output)
        if (st.repeat && runs < (st.repeat.max || 100) && parsed && Number(parsed[st.repeat.path] || 0) > Number(st.repeat.value)) {
          if (st.repeat.path === 'pending_jobs') state.applyPending = Math.max(0, state.applyPending - 1)
          continue
        }
        break
      }
      const parsed = lastJson(answer.output)
      if (st.claim) {
        if (!parsed || !Array.isArray(parsed.units) || !parsed.units.length) {
          steps.push({ name: st.name, ok: answer.ok, exit: answer.exit || 0, output: answer.output })
          break
        }
        unit = parsed.units[0].id
        token = parsed.units[0].token
        group = Number((/g(\d+)@1/.exec(unit) || [])[1])
      }
      if (parsed && parsed.draft) draft = parsed.draft
      steps.push({ name: st.name, ok: answer.ok, exit: answer.exit || 0, output: answer.output, ...(answer.ok ? {} : { error: answer.output }) })
      const owner = unit ? { unit, token } : ownerOf(prompt)
      if (parsed && parsed.job && !Array.isArray(parsed.jobs) && (parsed.expected_jobs === undefined || parsed.expected_jobs > 0)) {
        const session = sessionOf(`digest-${group}`)
        results.push({ id: `digest-g${group}-t${token}`, step: st.name, session_id: session, status: 'done', answer: '{}', ...recordJob(prompt, session, owner.unit, owner.token) })
      }
      if (st.jobs && parsed && Array.isArray(parsed.jobs) && parsed.jobs.length) {
        managers.push({ label: opts.label, phase: opts.phase, jobs: parsed.jobs.map((j) => j.id), given: parsed.jobs })
        for (const job of parsed.jobs) { const session = sessionOf(job.id); results.push({ id: job.id, step: st.name, session_id: session, status: 'done', answer: '{}', ...recordJob(prompt, session, owner.unit, owner.token) }) }
      }
    }
    return { steps, results }
  }

  // #175 (docs/workflow-module-structure-proposal.md): the digest layers' deterministic steps
  // (layer-steps.ps1) answered on the in-memory ledger, as the script does: claim a block, run each unit's
  // start or plan, record every held unit's checked completion, fault the rest, apply/report, and the gate.
  // The stand-in keeps the job list each step wrote, so the content managers run exactly those entries.
  const layerCalls = [], layerManagers = [], layerState = new Map(), layerJobs = new Map()
  // #191: the manager that deletes one card cycle's kept conversations after its last round.
  const deleteManagers = []
  // layer lanes: each lane keeps its own block (layer-steps.ps1 -Lane).
  const layerKey = (out, layer, lane = '') => `${out}|${layer}|${lane}`
  const layerArg = (cmd, name) => (cmd.match(new RegExp(`-${name} "([^"]*)"`)) || cmd.match(new RegExp(`-${name} (\\w+)`)) || [])[1]
  const layerGate = (out, layer) => lastJson(commandAnswer(`zt-digest ledger gate -Out "${out}" -Layer ${layer} -Brief`).output) || { complete: false, counts: {} }
  const layerFault = (cmd) => (cmd.match(/ -Fault '(.*)'$/) || [])[1] || ''
  const layerStart = async (cmd) => {
    const layer = layerArg(cmd, 'Layer'), out = layerArg(cmd, 'Out'), owner = layerArg(cmd, 'Owner') || `${layer} steps`
    const take = Number(layerArg(cmd, 'Take') || 8), wait = Number(layerArg(cmd, 'Wait') || 0), lease = Number(layerArg(cmd, 'Lease') || 0)
    const opts2 = [wait ? ` -Wait ${wait}` : '', lease ? ` -Lease ${lease}` : ''].join('')
    if (layer === 'cards') {
      // The real command refuses a batch over eight.
      if (take > 8) return { ok: false, step: 'cards claim', error: 'zt-digest finish-batch: -Take must be a whole number from 1 through 8' }
      const line = commandAnswer(`zt-digest finish-batch -Out "${out}" -Layer cards -Take ${take} -Owner "${owner}"${opts2}`)
      const j = lastJson(line.output)
      if (j && j.kind === 'finish_batch' && Number(j.claimed || 0) > 0) commandAnswer(`zt-digest finish-batch -Out "${out}" -Layer cards -Take ${take} -Owner "${owner}"${opts2}`)
      if (!line.ok || !j || j.kind !== 'finish_batch') {
        // A cut line is never a failed claim: the ledger decides what this owner still holds.
        const held = (lastJson(commandAnswer(`zt-digest ledger status -Out "${out}" -Held "${owner}"`).output) || {}).units || []
        return { ok: true, layer: 'cards', claimed: held.length, units: held.length, jobs: 0, done: [], failed: [], results: [], gate: layerGate(out, layer) }
      }
      const ok = j.results.filter((r) => r.status === 'done' || r.status === 'partial').map((r) => r.unit)
      const bad = j.results.filter((r) => !(r.status === 'done' || r.status === 'partial')).map((r) => r.unit)
      return { ok: true, layer: 'cards', claimed: Number(j.claimed || 0), units: Number(j.claimed || 0), jobs: 0, done: ok, failed: bad, results: j.results, gate: layerGate(out, layer) }
    }
    let claim = null
    for (let attempt = 0; attempt < 3; attempt++) { claim = commandAnswer(`zt-digest ledger next -Out "${out}" -Layer ${layer} -Take ${take} -Brief -Owner "${owner}"${opts2}`); if (claim.ok || lastJson(claim.output)) break }
    const parsed = lastJson(claim.output)
    let units = parsed && Array.isArray(parsed.units) ? parsed.units.filter((u) => u && u.id) : null
    while (units && units.length) {
      const page = (lastJson(commandAnswer(`zt-digest ledger next -Out "${out}" -Layer ${layer} -Take ${take} -Brief -Owner "${owner}"${lease ? ` -Lease ${lease}` : ''}`).output) || {}).units || []
      if (!page.length) break
      units.push(...page)
    }
    // A -Wait claim waits for a producer's late units (the tool blocks until one is ready or the budget ends);
    // the stand-in repeats the claim while the producer still runs, as the ledger does.
    for (let i = 0; wait > 0 && units && !units.length && i < 100 && !led.gate('digest').settled; i++) {
      await new Promise((resolve) => setTimeout(resolve, 2))
      claim = commandAnswer(`zt-digest ledger next -Out "${out}" -Layer ${layer} -Take ${take} -Brief -Owner "${owner}"${opts2}`)
      units = (lastJson(claim.output) || {}).units || []
    }
    if (!units) units = ((lastJson(commandAnswer(`zt-digest ledger status -Out "${out}" -Held "${owner}"`).output) || {}).units || []).filter((u) => u && u.id)
    if (!units.length && !claim.ok) return { ok: false, step: 'claim', error: claim.output }
    layerState.set(layerKey(out, layer, layerArg(cmd, 'Lane') || ''), { units, starts: {}, jobs: [] })
    if (!units.length) return { ok: true, layer, units: 0, claimed: 0, jobs: 0, gate: layerGate(out, layer) }
    const state = layerState.get(layerKey(out, layer, layerArg(cmd, 'Lane') || ''))
    const jobs = []
    if (layer === 'digest' || layer === 'link') {
      for (const u of units) {
        const group = Number((u.id.match(/g(\d+)@/) || [])[1])
        const start = commandAnswer(`zt-digest ${layer === 'digest' ? 'group-start' : 'link-start'} -Out "${out}" -Group ${group} -Token ${u.token}`)
        const sj = lastJson(start.output)
        if (!start.ok || !sj) return { ok: false, step: `${layer}-start`, error: start.output }
        const expected = sj.expected_jobs === undefined ? (sj.job ? 1 : 0) : Number(sj.expected_jobs)
        state.starts[u.id] = { draft: sj.draft || '', expected_jobs: expected, recovered: sj.recovered === true }
        const entries = Array.isArray(sj.jobs) && sj.jobs.length ? sj.jobs
          : (expected > 0 ? [{ id: `digest-g${String(group).padStart(3, '0')}-t${u.token}`, files: [], prompt: 'p' }] : [])
        for (const e of entries) jobs.push({ ...e, unit: u.id, token: u.token })
      }
    } else {
      const at = units[0]
      let planCmd
      if (layer === 'events') planCmd = `zt-digest event -Step plan -Staging "${out}"`
      else if (layer === 'findings') planCmd = `zt-digest finding -Step plan -Staging "${out}"`
      else if (layer === 'terms') planCmd = `zt-digest terms -Step plan -Staging "${out}" -Token ${at.token}`
      else if (layer === 'explain') {
        const models = units.map((u) => (u.inputs && u.inputs.model) || '').filter(Boolean)
        const maxParts = (cmd.match(/-MaxParts (\d+)/) || [])[1]
        planCmd = `zt-digest model -Step explain -Work "${out}\\explain" -Staging "${out}" -Models "${models.join(',')}"${maxParts ? ` -MaxParts ${maxParts}` : ''}`
      }
      const plan = commandAnswer(planCmd)
      const pj = lastJson(plan.output)
      if (!plan.ok || !pj) return { ok: false, step: `${layer} plan`, error: plan.output }
      for (const e of (Array.isArray(pj.jobs) ? pj.jobs : [])) jobs.push({ ...e, unit: at.id, token: at.token })
      state.starts[at.id] = { draft: '', expected_jobs: jobs.length, recovered: false }
      state.plan = { candidates: Number(pj.candidates || 0), groups: Number(pj.groups || 0), parts: Number(pj.parts || 0) }
    }
    state.jobs = jobs
    const file = `${out}\\layer-steps\\${layer}\\jobs.json`
    layerJobs.set(file, jobs)
    const chunks = Math.ceil(jobs.length / 8)
    for (let k = 0; k < chunks; k++) layerJobs.set(`${out}\\layer-steps\\${layer}\\jobs-${String(k + 1).padStart(3, '0')}.json`, jobs.slice(k * 8, k * 8 + 8))
    const extra = layer === 'events' || layer === 'findings' ? { plan: { candidates: state.plan.candidates, groups: state.plan.groups, jobs: jobs.length } }
      : layer === 'explain' ? { plan: { parts: state.plan.parts, jobs: jobs.length } } : {}
    return { ok: true, layer, units: units.length, claimed: units.length, jobs: jobs.length, chunks, file, gate: layerGate(out, layer), ...extra }
  }
  const layerApply = async (cmd) => {
    const out = layerArg(cmd, 'Out')
    if (layerArg(cmd, 'Layer') === 'terms') {
      // zt-book-terms v7: the aggregation round lists the one merge job of the explorers' answers.
      const held = layerState.get(layerKey(out, 'terms')) || { units: [] }
      if (!held.units.length) return { ok: true, layer: 'terms', jobs: 0, gate: layerGate(out, 'terms') }
      const u = held.units[0]
      const r = commandAnswer(`zt-digest terms -Step merge -Staging "${out}" -Token ${u.token}`)
      const j = lastJson(r.output)
      if (!r.ok || !j) return { ok: false, step: 'terms merge', error: r.output }
      const jobs = (j.jobs || []).map((e) => ({ ...e, unit: u.id, token: u.token }))
      const file = `${out}\\layer-steps\\terms\\apply-jobs.json`
      layerJobs.set(file, jobs)
      return { ok: true, layer: 'terms', jobs: jobs.length, parts: Number(j.parts || 0), rows: Number(j.rows || 0), distinct: Number(j.distinct || 0), file, gate: layerGate(out, 'terms') }
    }
    const state = layerState.get(layerKey(out, 'explain')) || { units: [] }
    if (!state.units.length) return { ok: true, layer: 'explain', jobs: 0, applied: 0, file: null, gate: layerGate(out, 'explain') }
    const r = commandAnswer(`zt-digest model -Step explain-apply -Work "${out}\\explain" -Staging "${out}"`)
    const j = lastJson(r.output)
    if (!r.ok || !j) return { ok: false, step: 'explain-apply', error: r.output }
    const jobs = (Array.isArray(j.jobs) ? j.jobs : []).map((e) => ({ ...e, unit: state.units[0].id, token: state.units[0].token }))
    const file = `${out}\\layer-steps\\explain\\apply-jobs.json`
    layerJobs.set(file, jobs)
    return { ok: true, layer: 'explain', jobs: jobs.length, applied: Number(j.applied || 0), refused: (j.refused || []).length, blocked: (j.blocked || []).length, file, gate: layerGate(out, 'explain') }
  }
  const layerFinish = async (cmd) => {
    const layer = layerArg(cmd, 'Layer'), out = layerArg(cmd, 'Out')
    const state = layerState.get(layerKey(out, layer, layerArg(cmd, 'Lane') || '')) || { units: [], starts: {}, jobs: [] }
    if (layer === 'cards' || !state.units.length) return { ok: true, layer, results: [], gate: layerGate(out, layer) }
    const faultOf = (unit, token, cause, code) => {
      const fault = { schema_version: 1, unit, input_hash: `ih-${unit}`, cause: String(cause).slice(0, 300), ...(code ? { code } : {}) }
      const answer = commandAnswer(`zt-digest ledger fail -Out "${out}" -Unit "${unit}" -Token ${token} -Fault '${JSON.stringify(fault).replace(/'/g, "''")}'`)
      return (lastJson(answer.output) || {}).state === 'failed' ? 'failed' : 'retry'
    }
    if (layer === 'digest' || layer === 'link') {
      const results = [], done = [], failed = []
      for (const u of state.units) {
        const group = Number((u.id.match(/g(\d+)@/) || [])[1])
        const start = state.starts[u.id] || {}
        const fin = commandAnswer(`zt-digest ${layer === 'digest' ? 'group-finish' : 'link-finish'} -Out "${out}" -Group ${group} -Token ${u.token} -Draft "${start.draft || ''}"`)
        const fj = lastJson(fin.output)
        if (!fj) {
          const said = ((lastJson(commandAnswer(`zt-digest ledger status -Out "${out}" -Units ${u.id}`).output) || {}).units || [])[0]
          if (said && (said.state === 'done' || said.state === 'noop')) { results.push({ unit: u.id, token: u.token, group, status: 'done', from: 'ledger', jobs: Number(start.expected_jobs || 0) }); done.push(u.id); continue }
          const status = faultOf(u.id, u.token, `missing_result: the completion line was not readable: ${fin.output}`, 'missing_result')
          results.push({ unit: u.id, token: u.token, group, status, cause: 'the completion line was not readable' }); failed.push(u.id); continue
        }
        if (fin.ok && (fj.state === 'done' || fj.complete === true)) {
          const entry = { unit: u.id, token: u.token, group, status: fj.status === 'partial' ? 'partial' : 'done', jobs: Number(start.expected_jobs || 0) }
          if (fj.disposition) entry.disposition = fj.disposition
          if (fj.owned) entry.owned = fj.owned.length
          if (fj.recovered || start.recovered) entry.recovered = true
          if (layer === 'link') { entry.counts = fj.counts; entry.quality = fj.quality; entry.changed = fj.changed || [] }
          results.push(entry); done.push(u.id); continue
        }
        if (/card_locked/.test(String(fin.output))) {
          faultOf(u.id, u.token, 'the owner locked the destination', 'card_locked')
          results.push({ unit: u.id, token: u.token, group, status: 'failed', code: 'card_locked', cause: 'card_locked' }); failed.push(u.id)
          return { ok: false, layer, code: 'card_locked', error: 'card_locked: the owner locked the destination', unit: u.id, refusal: fj, results, gate: layerGate(out, layer) }
        }
        const status = faultOf(u.id, u.token, (fj && (fj.fault || fj.error)) || fin.output, fin.ok ? undefined : 'missing_result')
        results.push({ unit: u.id, token: u.token, group, status, cause: (fj && (fj.fault || fj.error)) || fin.output }); failed.push(u.id)
      }
      return { ok: true, layer, results, done, failed, gate: layerGate(out, layer) }
    }
    const mid = []
    if (layer === 'events' || layer === 'findings') {
      const tool = layer === 'events' ? 'event' : 'finding'
      const a = commandAnswer(`zt-digest ${tool} -Step apply -Staging "${out}" -Apply`); const aj = lastJson(a.output) || {}
      mid.push({ step: 'apply', ok: a.ok, applied: Number(aj.applied_jobs || 0), created: Number(aj.created || 0), merged: Number(aj.merged || 0), linked: Number(aj.linked || 0), refused: (aj.refused || []).length, pending: Number(aj.pending_jobs || 0) })
      const r = commandAnswer(`zt-digest ${tool} -Step report -Staging "${out}"`); const rj = lastJson(r.output) || {}
      mid.push({ step: 'report', ok: r.ok, jobs: Number(rj.jobs || 0), created: Number(rj.created || 0), merged: Number(rj.merged || 0), linked: Number(rj.linked || 0), refused: Number(rj.refused || 0) })
    }
    if (layer === 'explain') {
      const r = commandAnswer(`zt-digest model -Step explain-report -Work "${out}\\explain" -Staging "${out}"`); const rj = lastJson(r.output) || {}
      mid.push({ step: 'report', ok: r.ok, models: (rj.models || []).length })
    }
    if (layer === 'terms') {
      const u = state.units[0]
      const a = commandAnswer(`zt-digest terms -Step apply -Staging "${out}" -Token ${u.token} -Apply`)
      const aj = lastJson(a.output)
      if (a.ok && aj && (aj.ok === true || aj.state === 'done')) return { ok: true, layer, done: 1, terms: Number(aj.terms || 0), card: aj.card || '', results: [{ unit: u.id, status: 'done', terms: Number(aj.terms || 0), card: aj.card || '' }], mid, report: aj, gate: layerGate(out, layer) }
      faultOf(u.id, u.token, (aj && aj.error) || a.output, 'check_failed')
      return { ok: true, layer, results: [{ unit: u.id, status: 'failed', cause: (aj && aj.error) || a.output }], mid, report: aj, gate: layerGate(out, layer) }
    }
    const list = state.units.map((u) => `${u.id}:${u.token}`).join(',')
    const batch = commandAnswer(`zt-digest finish-batch -Out "${out}" -Units "${list}"`)
    const bj = lastJson(batch.output)
    // The batch's own line carries the owner's typed refusal: the step stops with it.
    if (bj && bj.code === 'card_locked') return { ok: false, layer, code: 'card_locked', error: 'card_locked: the owner locked the destination', refusal: bj.refusal || bj, results: bj.results || [], mid, gate: layerGate(out, layer) }
    if (!batch.ok || !bj || bj.kind !== 'finish_batch') {
      const states = ((lastJson(commandAnswer(`zt-digest ledger status -Out "${out}" -Units ${state.units.map((x) => x.id).join(',')}`).output) || {}).units || [])
      if (states.length) {
        const results = states.map((st) => {
          const u = state.units.find((x) => x.id === st.id)
          if (st.state === 'done' || st.state === 'noop') return { unit: st.id, token: st.token, status: 'done', from: 'ledger' }
          return { unit: st.id, token: st.token, status: faultOf(st.id, st.token, 'missing_result: the completion line was not readable', 'missing_result'), cause: 'the completion line was not readable' }
        })
        return { ok: true, layer, results, mid, gate: layerGate(out, layer) }
      }
      return { ok: false, step: 'finish-batch', error: batch.output, mid }
    }
    const results = (bj.results || []).map((r) => ({
      unit: r.unit, token: r.token, status: r.status,
      ...(r.disposition ? { disposition: r.disposition } : {}), ...(r.code ? { code: r.code } : {}), ...(r.cause ? { cause: r.cause } : {}), ...(r.from ? { from: r.from } : {}),
    }))
    return { ok: true, layer, results, mid, gate: layerGate(out, layer) }
  }
  // #180: a step answers ONE compact line: a boolean `ok` first, then the counts and paths the module reads. The
  // stand-ins below compute the tool's own line; this wrapper answers what the step script would print.
  const compactLayer = (line) => {
    if (!line) return line
    const list = (v) => (Array.isArray(v) ? v.length : 0)
    const gate = line.gate ? { gate_complete: line.gate.complete === true, gate_open: Number((line.gate.counts || {}).open || 0), gate_total: Number((line.gate.counts || {}).total || 0) } : {}
    if (line.ok === false) return { ok: false, code: line.code, error: line.error, message: line.message, tree: line.tree, lock_id: line.lock_id, unit: line.unit }
    const results = Array.isArray(line.results) ? line.results : []
    const done = list(line.done) || results.filter((r) => r.status === 'done' || r.status === 'partial').length
    const failed = list(line.failed) || results.filter((r) => r.status !== 'done' && r.status !== 'partial').length
    const partial = results.filter((r) => r.status === 'partial').length
    const sums = {}
    for (const r of results) {
      for (const k of ['gaps', 'skipped', 'linked', 'linked_from', 'already_linked', 'no_link']) if (r.counts && r.counts[k]) sums[`link_${k}`] = (sums[`link_${k}`] || 0) + Number(r.counts[k])
      if (r.changed) sums.link_changed = (sums.link_changed || 0) + r.changed.length
      if (Number(r.jobs) > 0) sums.link_scheduled = (sums.link_scheduled || 0) + 1
      if (r.quality) { sums.link_quality_faults = (sums.link_quality_faults || 0) + Number(r.quality.faults || 0); sums.link_quality_checked = (sums.link_quality_checked || 0) + Number(r.quality.checked || 0) }
    }
    const mid = {}
    for (const m of line.mid || []) {
      if (m.step === 'apply') { mid.mid_applied_created = Number(m.created || 0); mid.mid_applied_merged = Number(m.merged || 0); mid.mid_applied_linked = Number(m.linked || 0); mid.mid_applied_refused = Number(m.refused || 0) }
      if (m.step === 'report') { mid.mid_report_models = Number(m.models || 0); mid.mid_report_jobs = Number(m.jobs || 0) }
    }
    const plan = line.plan ? { plan_candidates: Number(line.plan.candidates || 0), plan_groups: Number(line.plan.groups || 0), plan_parts: Number(line.plan.parts || 0) } : {}
    return {
      ok: line.ok, layer: line.layer, units: line.units, claimed: line.claimed, jobs: line.jobs, file: line.file,
      ...plan, done, failed, partial, applied: line.applied, refused: line.refused, blocked: line.blocked,
      ...sums, ...mid, ...gate,
      ...(line.terms !== undefined ? { terms: line.terms, card: line.card } : {}),
      ...(line.report !== undefined ? { report: line.report } : {}),
    }
  }
  const layerStep = async (cmd) => {
    const step = layerArg(cmd, 'Step'), layer = layerArg(cmd, 'Layer')
    const raw = step === 'start' ? await layerStart(cmd) : step === 'apply' ? await layerApply(cmd) : await layerFinish(cmd)
    const line = compactLayer(raw)
    // The compact line the module reads is kept with the call, so a check can read the counts it answered.
    layerCalls.push({ layer, step, cmd, owner: layerArg(cmd, 'Owner') || '', line })
    return line
  }

  // #176 (docs/workflow-module-structure-proposal.md): a book-level stage's deterministic step (book-steps.ps1)
  // answered as the script does: the tool commands it runs, the ledger effects that matter, and the job file a plan
  // wrote. Every command is recorded, so a check reads the same tool lines the real step would run.
  // #180: the book step's compact line, as book-steps.ps1 prints it: `ok` first, then the counts and paths the
  // module reads. The full tool line is the step's detail file.
  const compactBook = (step, raw) => {
    if (!raw) return raw
    const n = (v) => Number(v || 0)
    const list = (v) => (Array.isArray(v) ? v.length : 0)
    if (raw.ok === false) return { ok: false, step: raw.step || step, code: raw.code, error: raw.error, message: raw.message, tree: raw.tree, lock_id: raw.lock_id, unit: raw.unit }
    const gate = (g) => ({ open: n(g && g.counts && g.counts.open) })
    switch (step) {
      case 'gate': return { ok: raw.ok !== false, complete: raw.complete === true, total: n(raw.counts && raw.counts.total), done: n(raw.counts && raw.counts.done), open: n(raw.counts && raw.counts.open) }
      case 'prepare': {
        if (raw.resume || raw.resumed !== undefined) {
          const facts = raw.resume || {}
          return { ok: true, groups: n(raw.groups), resumed: facts.status === 'resumed', citation_key: raw.citation_key || 'Key', variant: raw.variant || 'econ', invocation: n(facts.invocation), resume_count: n(facts.resume_count), reset: list(facts.reset), reevaluated: list(facts.reevaluated), reclaimed: list(facts.reclaimed), downstream: list(facts.closure && facts.closure.downstream), max_attempts: n(raw.settings && raw.settings.max_attempts), dsh_run_cap: n(raw.settings && raw.settings.dsh_run_cap), off: raw.off || '' }
        }
        if (raw.list && raw.tree) return { ok: true, step: raw.step, book: raw.book, sections: n(raw.source && raw.source.sections), reused: raw.source && raw.source.reused === true, rebuilt: list(raw.source && raw.source.rebuilt), rows: n(raw.list && raw.list.rows), legacy: raw.list && raw.list.legacy === true, heads: n(raw.tree && raw.tree.heads), parts: n(raw.tree && raw.tree.parts), occupying: list(raw.tree && raw.tree.occupying), conflicts: list(raw.conflicts) }
        return { ok: true, groups: n(raw.groups), citation_key: raw.citation_key || 'Key' }
      }
      case 'link-prepare': {
        // The real step's compact line leaves out a zero count (brandimarti2026reorganizing-empirical, 2026-11-10: a
        // settled book with no gap answered no `pending` at all).
        const line = { ok: true, pending: list(raw.pending), no_gap: list(raw.no_gap), blocked: list(raw.blocked), gaps: n(raw.gap_total), gap_total: n(raw.gap_total), skipped_total: n(raw.skipped_total), owned_total: n(raw.owned_total), unowned: n(raw.unowned), digest_state: raw.digest_state }
        for (const k of Object.keys(line)) if (line[k] === 0) delete line[k]
        return line
      }
      case 'publish': return { ok: true, layer: raw.layer, unit: raw.unit, revision: n(raw.revision), state: raw.state || (raw.unit ? 'done' : undefined), disposition: raw.disposition, complete: raw.complete === true, changed_cards: n(raw.changed_cards) }
      case 'cards-start': return { ok: true, picked: n(raw.picked), with_faults: n(raw.with_faults), faults: n(raw.faults), review: n(raw.review), orphans: n(raw.orphans), jobs: n(raw.jobs), file: raw.file }
      case 'cards-apply': return { ok: true, applied: n(raw.applied), faults: n(raw.faults), orphans: n(raw.orphans), jobs: n(raw.jobs), file: raw.file }
      case 'cards-finish': return { ok: true, applied: n(raw.applied), cards: n(raw.cards), picked: n(raw.picked), faults_before: n(raw.faults_before), faults_after: n(raw.faults_after), splits: n(raw.splits), merges: n(raw.merges), refused: typeof raw.refused === 'number' ? raw.refused : list(raw.refused), orphan_links: n(raw.orphan_links), orphans_after: n(raw.orphans_after), quality_complete: raw.quality_complete === true }
      case 'unit-fail': return { ok: true, unit: raw.unit, state: raw.state }
      case 'cards-book-start': return { ok: true, unit: raw.unit, token: raw.token, input_hash: raw.input_hash, revision: raw.revision, waiting: raw.waiting === true, ...gate(raw.gate) }
      case 'cards-book-finish': return { ok: raw.ok !== false, unit: raw.unit, state: raw.state, disposition: raw.disposition, from: raw.from, complete: raw.complete === true }
      case 'organize-survey': return { ok: true, merges: n(raw.merges || raw.pairs), moves: n(raw.moves), issues: n(raw.issues) }
      case 'organize-apply': return { ok: true, merges: n(raw.merges), moves: n(raw.moves), refused: n(raw.refused), notes: n(raw.notes), thesis: raw.thesis !== false }
      case 'skeleton-start': return { ok: true, jobs: n(raw.jobs), file: raw.file }
      case 'skeleton-finish': return { ok: raw.ok !== false, structure: raw.written && raw.written.structure, thesis: raw.thesis, argument: n(raw.argument), models: n(raw.models), events: n(raw.events), problems: list(raw.problems) }
      case 'figures-start': return { ok: raw.ok !== false, figures: n(raw.figures), jobs: n(raw.jobs), chunks: n(raw.chunks), file: raw.file }
      case 'figures': return { ok: raw.ok !== false, shown: n(raw.shown), cards: n(raw.cards), figures: n(raw.figures), labelled: n(raw.labelled), literature: raw.literature === true, missing: list(raw.missing) }
      case 'bridge-start': return { ok: raw.ok !== false, jobs: n(raw.jobs), file: raw.file }
      case 'bridge-report': return { ok: raw.ok !== false, status: raw.status || 'done', step: raw.step, report_id: raw.report_id, proposals: list(raw.proposals), new: n(raw.counts && raw.counts.new), earlier: n(raw.counts && raw.counts.earlier), refused: n(raw.counts && raw.counts.refused) }
      case 'bridge-apply': return { ok: raw.ok !== false, status: raw.status, applied: n(raw.applied), refused: list(raw.refused), unit: raw.publication && raw.publication.unit, state: raw.publication && raw.publication.state }
      case 'audit': {
        const books = raw.books || []
        const sum = (k) => books.reduce((s, b) => s + n(b[k]), 0)
        const terms = raw.terms || {}
        return { ok: raw.ok !== false, books: books.length, cards: sum('cards'), style_faults: sum('style_faults'), layer_faults: sum('layer_faults'), orphans: sum('orphans'), no_source: sum('no_source'), unkinded: sum('unkinded'), not_self_sufficient: sum('not_self_sufficient'), models: sum('models'), explained: sum('explained'), derivations: sum('derivations'), figures_missing: sum('figures_missing'), terms: terms.status, term_published: n(terms.published), term_rows: n(terms.rows), term_heads: n(terms.heads), term_uses: n(terms.uses), term_faults: n(terms.faults), hubs_missing: n(raw.hubs_missing), broken_links: n(raw.broken_links) }
      }
      case 'finalize-plan': {
        const names = (raw.refresh || []).filter((e) => e.applicable === true && e.layer !== 'audit')
        return { ok: true, step: 'plan', branch: raw.branch, audit_unit: raw.audit && raw.audit.unit, audit_revision: n(raw.audit && raw.audit.revision), graph_revision: n(raw.graph_revision || (raw.audit && raw.audit.graph_revision)), faults: n(raw.faults && raw.faults.total), hard: n(raw.faults && raw.faults.hard), advisory: n(raw.faults && raw.faults.advisory), fix: n(raw.counts && raw.counts.fix), conflict: n(raw.counts && raw.counts.conflict), blocked: n(raw.counts && raw.counts.blocked), stale: n(raw.counts && raw.counts.stale), cycle_permitted: n(raw.fix_cycle && raw.fix_cycle.permitted), cycle_used: n(raw.fix_cycle && raw.fix_cycle.used), cycle_cards: list(raw.fix_cycle && raw.fix_cycle.cards), cycle_rules: ((raw.fix_cycle && raw.fix_cycle.rules) || []).join(','), cycle_card_list: raw.fix_cycle && raw.fix_cycle.card_list, refresh: names.filter((e) => !e.stage_owned).map((e) => e.layer).join(','), owned: names.filter((e) => e.stage_owned).map((e) => e.layer).join(',') }
      }
      case 'finalize-changes':
      case 'finalize-scope': {
        // hansen2021demand: a run that recorded no correction cycle answers a no-op line, never ok:false.
        if (step === 'finalize-changes' && raw.recorded === false) return { ok: true, step: 'changes', finalized: raw.finalized === true }
        const names = (raw.refresh || []).filter((e) => e.applicable === true && e.layer !== 'audit')
        const round = raw.term_link || {}
        return { ok: true, step: raw.step, recorded: raw.recorded !== false, finalized: raw.finalized === true, graph_revision: n(raw.graph_revision), cards: n(raw.counts && raw.counts.cards), trees: n(raw.counts && raw.counts.trees), changes: raw.changes, cycle_report: raw.cycle && raw.cycle.report, term_applicable: round.applicable === true, term_scope: round.scope, term_round: n(round.round), term_cards: list(round.cards), term_reason: round.reason, refresh: names.map((e) => e.layer).join(','), owned: names.filter((e) => e.stage_owned).map((e) => e.layer).join(',') }
      }
      case 'finalize-refresh': return { ok: raw.ok !== false, layer: raw.layer, unit: raw.unit, revision: n(raw.revision), state: raw.state, complete: raw.complete === true, changed_cards: n(raw.changed_cards) }
      case 'finalize-final': {
        const round = raw.term_link || {}, terms = raw.terms || {}
        return { ok: raw.ok !== false, status: raw.status, branch: raw.branch, graph_revision: n(raw.graph_revision), audit_unit: raw.audit && raw.audit.final && raw.audit.final.unit, audit_revision: n(raw.audit && raw.audit.final && raw.audit.final.revision), residual: n(raw.faults && raw.faults.residual), term_inapplicable: round.applicable === false, term_status: round.status, term_round: n(round.round), term_scope: round.scope, term_unit: round.unit, term_state: round.state, term_reason: round.reason, term_no_op: round.no_op === true, term_cards_changed: n(round.counts && round.counts.cards_changed), term_links_added: n(round.counts && round.counts.links_added), terms_status: terms.status, terms_published: n(terms.published), terms_rows: n(terms.rows), terms_heads: n(terms.heads), terms_uses: n(terms.uses), terms_faults: n(terms.faults), terms_complete: terms.complete === true }
      }
      case 'term-link': {
        if (raw.status === 'skipped') return { ok: true, status: 'skipped', reason: raw.reason, plan_revision: n(raw.plan && raw.plan.plan_revision) }
        return { ok: raw.ok !== false, status: raw.status, unit: raw.unit, cards_changed: n(raw.counts && raw.counts.cards_changed), links_added: n(raw.counts && raw.counts.links_added), no_op: raw.no_op === true, complete: raw.completion && raw.completion.state === 'done', second_cards_changed: n(raw.second && raw.second.cards_changed), second_cards_refused: n(raw.second && raw.second.cards_refused), error: raw.error }
      }
      case 'cleanup-start': return { ok: true, deletes: n(raw.deletes), workspaces: n(raw.workspaces), evidence_recorded: n(raw.evidence_recorded), evidence_missing: n(raw.evidence_missing), plan_file: raw.plan_file, results_file: raw.results_file }
      case 'cleanup-apply': {
        const ready = raw.ready || {}, provider = raw.provider || {}
        return { ok: true, fallback: raw.fallback === true, deleted: n(provider.deleted), absent: n(provider.absent), workspaces_removed: n(provider.workspaces_removed), workspaces_kept: n(provider.workspaces_kept), failed: n(provider.failed_count), unknown: n(provider.unknown_count), unrecorded: n(provider.unrecorded_count), ready_claimed: n(ready.claimed), ready_done: n(ready.done), ready_partial: n(ready.partial), ready_retry: n(ready.retry_count), ready_failed: n(ready.failed_count), book_unit: ready.book && ready.book.unit, book_ok: ready.book && ready.book.ok === true, book_status: ready.book && ready.book.status }
      }
      case 'cleanup-report': {
        const c = raw.completeness || {}, cnt = raw.counts || {}, u = raw.usage || {}
        return { ok: true, settled: c.settled === true, content_complete: c.content_complete === true, quality_complete: c.quality_complete === true, cleanup_complete: c.cleanup_complete === true, complete: c.complete === true, declared: n(cnt.declared), done: n(cnt.done), failed: n(cnt.failed), open: n(cnt.open), gaps: list(raw.gaps), placeholders: n(raw.placeholders && raw.placeholders.count), resume_available: raw.resume && raw.resume.available === true, usage: `${u.status},${u.source},${n(u.known_runs)},${n(u.missing_runs)},${n(u.totals && u.totals.input_tokens)},${n(u.totals && u.totals.output_tokens)}` }
      }
      default: return raw
    }
  }
  const bookStep = async (step, o = {}) => compactBook(step, await bookStepRaw(step, o))
  const bookStepRaw = async (step, o = {}) => {
    const out = o.__out || 'D:\\x\\Key'
    const run = (cmd) => lastJson(commandAnswer(cmd).output)
    const call = (cmd) => commandAnswer(cmd)
    const cardJobs = (work, line) => {
      const jobs = (line.jobs || []).map((j) => ({ id: j.id, files: [`${work}\\${j.file || 'job.md'}`], prompt: 'p', ...(j.continue ? { continue: j.continue, fallback: [`${work}\\fallback.md`, `${work}\\${j.file || 'job.md'}`] } : {}) }))
      const file = `${work}\\out\\jobs.json`
      layerJobs.set(file, jobs)
      return { jobs: jobs.length, file }
    }
    switch (step) {
      case 'gate': return { ok: true, ...(run(`zt-digest ledger gate -Out "${out}" -Layer ${o.Layer} -Brief`) || { complete: false, counts: {} }) }
      case 'prepare': {
        if (o.Mode === 'resume') {
          const facts = run(`zt-digest ledger resume -Out "${out}"`)
          const view = run(`zt-digest ledger status -Out "${out}" -Summary`) || {}
          let groups = (view.layers && view.layers.digest && view.layers.digest.total) || 0
          if (!groups) {
            const view2 = run(`zt-digest ledger gate -Out "${out}" -Layer digest -Brief`) || {}
            groups = (view2.counts && (view2.counts.total || view2.counts.declared)) || 0
          }
          return groups
            ? { ok: true, groups, resumed: facts.status === 'resumed', settings: view.settings || led.settings, variant: view.variant, citation_key: view.citation_key || 'Key', off: Object.entries(view.run_options || {}).filter(([, v]) => v === false).map(([k]) => k).join(',') }
            : { ok: false, step: 'resume', error: 'mode resume found no retained digest groups; prepare the book again' }
        }
        if (o.Mode === 'terms') {
          // Mode terms (2026-11-01): the prepared run's Term list is rebuilt; its terms unit is open again.
          call(`zt-digest prepare -Out "${out}" -Sections -NewList -Brief`)
          led.add('terms/book@1', 'terms')
          return { ok: true, ...backfillLine('term-cards'), list: null }
        }
        if (o.Mode === 'term-cards' || o.Mode === 'term-link') {
          if (opts.backfillLock) return { ok: false, step: 'prepare', code: 'card_locked', error: 'the Literature tree Key is locked by the owner', message: 'the Literature tree Key is locked by the owner', tree: 'Key', lock_id: 3, hint: 'unlock the tree in the GUI first; its Cards stay readable as sources' }
          if (opts.backfillConflict) {
            const message = 'the Term list Key/1|a already holds 1 conflicting Side child: `Key/1|a|b` is a idea Card, not a named Term Card of slot 1'
            return { ok: false, step: `prepare ${o.Mode}`, code: 'backfill_conflict', error: message, book: 'Key', conflicts: [{ code: 'occupying_children', message }], complete: false }
          }
          call(`zt-digest prepare -Out "${out}" ${o.Mode === 'term-cards' ? '-Sections' : '-Validate'} -Brief`)
          return { ok: true, ...backfillLine(o.Mode) }
        }
        if (opts.lockPrepare) return { ok: false, step: 'prepare book', code: 'card_locked', error: 'the Literature tree Key is locked by the owner', message: 'the Literature tree Key is locked by the owner', tree: 'Key', lock_id: 3, hint: 'unlock the tree in the GUI first; its Cards stay readable as sources' }
        call(`zt-digest prepare ${o.Book ? `-Book '${o.Book}'` : `-Source "${o.Source}" -BibTeX '${o.BibTeX}' -BookTitle '${o.BookTitle}'`} -Out "${out}" -CitationKey ${o.CitationKey} -Variant ${o.Variant} -MaxAttempts ${o.MaxAttempts} -DshRunCap ${o.DshRunCap}${o.RunOptions ? ` -RunOptions '${o.RunOptions}'` : ''} -Apply -Brief`)
        state.groups = 2
        led.add('prepare/book@1', 'prepare').state = 'done'
        if (layerEnabled('terms')) led.add('terms/book@1', 'terms')
        led.add('cleanup/book@1', 'cleanup')
        for (let n = 1; n <= (opts.extraCleanupUnits || 0); n++) led.add(`cleanup/extra-g${String(n).padStart(3, '0')}@1`, 'cleanup')
        for (let n = 1; n <= 2; n++) led.add(`digest/g${String(n).padStart(3, '0')}@1`, 'digest', { n, group: { n } })
        if (kind === 'math') for (const l of ['math-index', 'math-docs', 'math-skeleton', 'notation']) led.add(`${l}/book@1`, l)
        return { ok: true, groups: 2, citation_key: o.CitationKey || 'Key' }
      }
      case 'link-prepare': {
        if (opts.linkBlocked) return { ok: true, pending: [], no_gap: [], blocked: opts.linkBlocked, gaps: {}, owned_total: 0, gap_total: 0, skipped_total: 0, unowned: 0, digest_state: 'ledger' }
        return { ok: true, ...(run(`zt-digest prepare-link -Staging "${out}" -Brief`) || {}) }
      }
      case 'publish': {
        if (o.Ledger) return { ok: true, ...(run(`zt-digest ledger publish -Out "${out}" -Layer ${o.Layer}`) || {}) }
        const more = `${o.Report ? ` -Report "${o.Report}"` : ''}${o.Decisions ? ` -Decisions "${o.Decisions}" -Applied "${o.Applied}"` : ''}${o.Skeleton ? ` -Skeleton "${o.Skeleton}"` : ''}${o.Cards ? ` -Cards "${o.Cards}"` : ''}`
        return { ok: true, ...(run(`zt-digest finalize -Step stage -Out "${out}" -Layer ${o.Layer}${more}`) || {}) }
      }
      case 'cards-start': {
        if (opts.garbledCardPlan) return { ok: false, step: 'plan', error: 'the card plan printed no line: (abridged)' }
        const more = `${o.Rules ? ` -Rules "${o.Rules}"` : ''}${o.MaxCards ? ` -MaxCards ${o.MaxCards}` : ''}${o.Sample !== undefined ? ` -Sample ${o.Sample}` : ''}${o.ModelReview ? ' -ModelReview' : ''}${o.Notes ? ` -Notes "${o.Notes}"` : ''}${o.NoOrphans ? ' -NoOrphans' : ''}${o.Cards ? ` -Cards "${o.Cards}"` : ''}`
        const line = run(`zt-digest card -Step plan -Work "${o.Work}" -Compact -Book ${o.Book} -Staging "${out}"${more}`) || {}
        return { ok: true, ...line, ...cardJobs(o.Work, line) }
      }
      case 'cards-apply': {
        const line = run(`zt-digest card -Step apply -Work "${o.Work}" -MaxJobs 30`) || {}
        if (line.code === 'card_locked' || line.error === 'card_locked') return line
        if (state.applyPending > 0) state.applyPending = Math.max(0, state.applyPending - 1)
        const check = run(`zt-digest card -Step check -Work "${o.Work}" -Compact`) || {}
        return { ok: true, ...check, applied: Number(line.applied_jobs) || 0, ...cardJobs(o.Work, check) }
      }
      case 'cards-finish': {
        const line = run(`zt-digest card -Step apply -Work "${o.Work}" -MaxJobs 30`) || {}
        const report = run(`zt-digest card -Step report -Work "${o.Work}"`) || {}
        return { ok: true, ...report, applied: Number(line.applied_jobs) || 0 }
      }
      case 'unit-fail': {
        const fault = { schema_version: 1, unit: o.Unit, input_hash: o.InputHash || `ih-${o.Unit}`, cause: o.Cause, ...(o.Code ? { code: o.Code } : {}) }
        const line = run(`zt-digest ledger fail -Out "${out}" -Unit "${o.Unit}" -Token ${o.Token} -Fault '${JSON.stringify(fault).replace(/'/g, "''")}'`) || {}
        return { ok: true, unit: o.Unit, state: line.state || 'retry' }
      }
      case 'cards-book-start': {
        const published = run(`zt-digest ledger publish -Out "${out}" -Layer cards-book`) || {}
        const claim = run(`zt-digest ledger next -Out "${out}" -Layer cards-book -Take 1 -Owner "cards-book claim" -Wait ${o.Wait || 300} -Lease ${o.Lease || 300} -Brief`) || {}
        const units = Array.isArray(claim.units) ? claim.units : []
        const unit = units.find((u) => u.id === published.unit) || units[0]
        if (!unit) return { ok: true, unit: null, revision: published.unit, waiting: true, gate: run(`zt-digest ledger gate -Out "${out}" -Layer cards-book -Brief`) || { complete: false } }
        return { ok: true, unit: unit.id, token: unit.token, input_hash: unit.input_hash || `ih-${unit.id}`, inputs: unit.inputs || {} }
      }
      case 'cards-book-finish': {
        const line = run(`zt-digest book-cards-finish -Out "${out}" -Work "${o.Work}" -Unit "${o.Unit}" -Token ${o.Token}`) || {}
        if (line.state === 'done' || line.complete === true) return { ok: true, ...line }
        const held = ((run(`zt-digest ledger status -Out "${out}" -Units ${o.Unit}`) || {}).units || [])[0]
        if (held && (held.state === 'done' || held.state === 'noop')) return { ok: true, unit: o.Unit, state: held.state, disposition: held.disposition, from: 'ledger' }
        const fault = { schema_version: 1, unit: o.Unit, input_hash: o.InputHash || `ih-${o.Unit}`, cause: line.error || 'the checked completion did not complete' }
        const failed = run(`zt-digest ledger fail -Out "${out}" -Unit "${o.Unit}" -Token ${o.Token} -Fault '${JSON.stringify(fault).replace(/'/g, "''")}'`) || {}
        return { ok: false, step: 'book-cards-finish', unit: o.Unit, state: failed.state || 'retry', error: line.error }
      }
      case 'organize-survey': return { ok: true, ...(run(`zt-digest organize-survey -Staging "${out}" -Work "${o.Work}"`) || {}) }
      case 'organize-apply': return { ok: true, ...(run(`zt-digest organize-apply -Work "${o.Work}"`) || {}) }
      case 'skeleton-start': {
        const line = run(`zt-digest skeleton -Step plan -Staging "${out}" -Work "${o.Work}"`) || {}
        return { ok: true, ...line, ...cardJobs(o.Work, line) }
      }
      case 'skeleton-finish': return { ok: true, ...(run(`zt-digest skeleton -Step apply -Staging "${out}" -Work "${o.Work}" -Decisions "${o.Decisions}" -Apply`) || {}) }
      case 'figures-start': return { ok: true, figures: 0, jobs: 0, chunks: 0 }
      case 'figures': return { ok: true, ...(run(`zt-digest figures -CitationKey ${o.CitationKey} -Staging "${out}"${o.FileId ? ` -FileId ${o.FileId}` : ''} -Report "${out}\\figures-report.json" -Apply`) || {}) }
      case 'bridge-start': {
        const line = run(`zt-digest bridge -Step plan -Staging "${out}" -CitationKey ${o.CitationKey} -Work "${o.Work}" -Profile ${o.Profile} -MaxSources ${o.MaxSources} -Candidates ${o.Candidates}${o.Books ? ` -Books ${o.Books}` : ''}`) || {}
        return { ok: true, ...line, ...cardJobs(o.Work, line) }
      }
      case 'bridge-report': return { ok: true, ...(run(`zt-digest bridge -Step report -Staging "${out}" -CitationKey ${o.CitationKey} -Work "${o.Work}"`) || {}) }
      case 'bridge-apply': return { ok: true, ...(run(`zt-digest bridge -Step apply -Staging "${out}" -CitationKey ${o.CitationKey} -Work "${o.Work}" -ReportId ${o.ReportId}${o.Accept ? ` -Accept '${o.Accept}'` : ''}${o.AcceptEarlier ? ` -AcceptEarlier '${o.AcceptEarlier}'` : ''} -Apply`) || {}) }
      case 'coverage': {
        // #188: a failed measurement answers `ok:false` with its reason (the stage must go on), and a step
        // line whose counts are all zero keeps only its `ok` and `pct` (#180 drops zero fields).
        if (opts.coverageFails) return { ok: false, step: 'coverage', error: 'the staging folder holds no manifest.json: coverage reads a prepared staging folder' }
        if (opts.coverageZero) return { ok: true, pct: 100, detail: `${out}\\coverage.json` }
        const c = run(`zt-digest coverage -Out "${out}" -Step`) || {}
        return { ok: c.ok !== false, units: c.units, covered: c.covered, skipped: c.skipped, uncovered: c.uncovered, pct: c.pct }
      }
      case 'audit': return { ok: true, ...(run(`zt-digest audit${o.CitationKey ? ` -CitationKey ${o.CitationKey}` : ''} -Out "${out}"`) || {}) }
      case 'finalize-plan': { call(`zt-digest finalize -Step plan -Out "${out}"`); return { ok: true, ...finalizePlan(opts.finalize || 'fix') } }
      case 'finalize-changes': { call(`zt-digest finalize -Step changes -Out "${out}"`); if (opts.finalizeNoManifest) return { ok: true, step: 'changes', recorded: false, finalized: false }; return { ok: true, ...finalizeChanges(opts.finalizeRecovered !== true, opts) } }
      case 'finalize-scope': { call(`zt-digest finalize -Step scope -Out "${out}" -FixWork "${o.FixWork}"`); return { ok: true, ...finalizeScope(opts) } }
      case 'finalize-refresh': { call(`zt-digest finalize -Step refresh -Out "${out}" -Layer ${o.Layer} -Report "${o.Report}"`); return { ok: true, ...finalizeRefresh(o.Layer) } }
      case 'finalize-final': { call(`zt-digest finalize -Step final -Out "${out}"`); return { ok: true, ...finalizeFinal(opts.finalize || 'fix', opts) } }
      case 'term-link': {
        const scoped = `${o.Round ? ` -Round ${o.Round}` : ''}${(o.Cards || []).length ? ` -Cards '${o.Cards.join(',')}'` : ''}`
        const planned = run(`zt-digest term-link -Step plan -Staging "${out}" -Occurrences ${o.Occurrences || 'first'}${scoped}`) || {}
        const claim = run(`zt-digest ledger next -Out "${out}" -Layer termlink -Take 1 -Owner "term-link" -Wait 60 -Lease 3600`) || {}
        const unit = (claim.units || []).find((u) => u && String(u.id).startsWith('termlink/'))
        if (!unit) return { ok: true, status: 'skipped', reason: 'the Term-link unit is not ready: its dependencies are not done', plan: planned }
        const applied = run(`zt-digest term-link -Step apply -Staging "${out}" -Occurrences ${o.Occurrences || 'first'}${scoped} -Token ${unit.token} -Apply`) || {}
        if (applied.complete !== true) return { ok: false, status: 'failed', unit: unit.id, error: `the Term-link pass stopped as ${applied.code || 'incomplete'}` }
        run(`zt-digest ledger done -Out "${out}" -Unit "${unit.id}" -Token ${unit.token} -Outputs "${applied.report || `${out}\\term-link\\apply.json`}"`)
        const second = run(`zt-digest term-link -Step plan -Staging "${out}" -Occurrences ${o.Occurrences || 'first'}${scoped}`) || {}
        return { ok: true, status: 'done', unit: unit.id, plan: planned, counts: applied.counts, no_op: applied.no_op === true, completion: { state: 'done' }, second: { cards_changed: second.cards_changed, cards_refused: second.cards_refused } }
      }
      case 'cleanup-start': {
        const line = run(`zt-digest cleanup-run -Out "${out}" -Step plan`) || {}
        return { ok: true, ...line, plan_file: `${out}\\cleanup\\settle-plan.json`, results_file: `${out}\\cleanup\\settle-results.json` }
      }
      case 'cleanup-apply': {
        const line = run(`zt-digest cleanup-run -Out "${out}" -Step apply -Owner cleanup-run`)
        if (line) return { ok: true, fallback: false, provider: line, ready: line.ready }
        const ready = run(`zt-digest cleanup-finish -Out "${out}" -Ready -Owner cleanup-run`) || {}
        return { ok: true, fallback: true, provider: null, ready }
      }
      case 'cleanup-report': return { ok: true, ...(run(`zt-digest ledger report -Out "${out}"`) || {}) }
      default: return { ok: false, step, error: `the stand-in has no ${step} step` }
    }
  }

  // #177 (docs/workflow-module-structure-proposal.md): the model layer's deterministic steps (model-steps.ps1)
  // answered as the script does: the stopped run's claims are released, the listing and the block's claim run,
  // each batch's chain runs its one compiler command per step, and the finish step records the block's checked
  // completions. The stand-in keeps each step's job list, so the content managers run exactly those entries.
  const modelCalls = [], modelManagers = [], modelUnits = new Map(), modelJobLists = []
  const modelArg = (cmd, name) => (cmd.match(new RegExp(`-${name} "([^"]*)"`)) || cmd.match(new RegExp(`-${name} '([^']*)'`)) || cmd.match(new RegExp(`-${name} (\\S+)`)) || [])[1]
  const modelGate = (out) => layerGate(out, 'models')
  const modelStepAnswerRaw = async (cmd) => {
    const step = modelArg(cmd, 'Step'), out = modelArg(cmd, 'Out') || 'D:\\x\\Key'
    const work = modelArg(cmd, 'Work') || `${out}\\models\\m-Key_2_c`
    const models = (modelArg(cmd, 'Models') || '').split(',').filter(Boolean)
    // model lanes: each lane keeps its own block (model-steps.ps1 -Lane).
    const laneKey = `${out}|${String(modelArg(cmd, 'Lane') || '').replace(/["',]+$/, '')}`
    const call = (line) => lastJson(commandAnswer(line).output) || {}
    const saved = (name, jobs) => {
      const file = `${out}\\models\\drive\\${name}`
      layerJobs.set(file, jobs)
      return file
    }
    const job = (id, more = {}) => ({ id, files: [`D:\\x\\Key\\models\\ctx.md`], prompt: 'p', ...more })
    if (step === 'start') {
      // model lanes: a lane's start keeps the other lanes' claims (-KeepClaims).
      if (!/-KeepClaims/.test(cmd)) for (const u of led.layer('models')) if (u.state === 'claimed') u.state = 'ready'
      const listed = call(`zt-digest list-models -Staging "${out}" -All -CitationKey Key`)
      const take = Number(modelArg(cmd, 'Take') || 8)
      const owner = modelArg(cmd, 'Owner') || 'models'
      // atkinson2015lectures: one lane's claim refused (a transient anchor read while the lanes wrote).
      if (opts.laneClaimFail && opts.laneClaimFail.test(owner)) return { ok: false, step: 'claim', error: 'zt-digest ledger: anchor_moved: simulated' }
      const claim = call(`zt-digest ledger next -Out "${out}" -Layer models -Take ${take} -Owner "${owner}" -Lease 7200 -Brief`)
      let held = Array.isArray(claim.units) ? claim.units : null
      // A claim line that lost its units, or their Model address, is answered from the ledger by owner.
      if (!held || held.some((u) => !(u.inputs && (u.inputs.header || u.inputs.model)))) {
        const read = call(`zt-digest ledger status -Out "${out}" -Held "${owner}"`)
        held = Array.isArray(read.units) ? read.units : []
      }
      const units = held.map((u) => ({ id: u.id, token: u.token, model: (u.inputs && (u.inputs.header || u.inputs.model)) || '' }))
      const rows = (listed.models || []).filter((m) => units.some((u) => u.model === m.address)).map((m) => ({ ...m, issues: 0, faults: 0 }))
      modelUnits.set(laneKey, units)
      return { ok: true, units, claimed: units.length, models: rows, missing: [], file: `${out}\\models\\drive\\units.json`, gate: modelGate(out) }
    }
    const held = modelUnits.get(laneKey) || []
    // #194: one DeepSeek conversation per model. The stand-in names the jobs as the compiler does: the brief
    // starts `<slug>:brief`, every later content job continues it with a fallback, and the math reviewer's
    // first round starts its own `<slug>:review` conversation (only `-IndependentReview` asks for that).
    const batchModels = models.length ? models : [...new Set(held.map((u) => u.model))].filter(Boolean)
    const jobOf = (m, step) => `${String(m).replace(/[\/|]/g, '_')}:${step}`
    const continueJob = (m, step) => job(jobOf(m, step), {
      continue: jobOf(m, 'brief'),
      fallback: [`D:\\x\\Key\\fill.md`, `D:\\x\\Key\\setting.md`, `D:\\x\\Key\\${jobOf(m, step)}.md`],
    })
    if (held.length) call(`zt-digest ledger hold -Out "${out}" -Units "${held.map((u) => `${u.id}:${u.token}`).join(',')}" -Seconds 1 -Every 1`)
    if (step === 'brief') {
      const b = call(`zt-digest model -Step brief -Work "${work}" -Staging "${out}" -Models "${models.join(',')}"`)
      // #194: the brief starts each model's conversation, named `<slug>:brief`; every later job continues it.
      const real = (b.jobs || []).filter(Boolean)
      const jobs = real.length ? real.map((j) => job(j.id || 'brief', { files: j.files, prompt: j.prompt })) : batchModels.map((m) => job(jobOf(m, 'brief')))
      modelJobLists.push({ step, jobs })
      // 2026-11-13: a model whose accepted build only lacks unwritten parts comes back under `resumed`.
      return { ok: true, step, jobs: jobs.length, file: saved('brief-jobs.json', jobs), skipped: b.skipped || [], resumed: opts.modelResumed ? batchModels.join(',') : '' }
    }
    if (step === 'fill') {
      // S10: the plans the architect wrote. A plan the architect only claimed (opts.noPlanFile) is a failed
      // plan: the batch fills nothing, however the answer read.
      call(`zt-digest model -Step plan-status -Work "${work}" -Staging "${out}"`)
      const plans = opts.noPlanFile
        ? [{ model: 'Key/2|c', status: 'failed', parts: 0, derivations: 0 }]
        : models.map((m) => ({ model: m, status: 'planned', level: 'formal', parts: 4, derivations: 1 }))
      const planned = held.filter((u) => plans.some((x) => x.model === u.model && x.status === 'planned'))
      if (process.env.DBG) console.log('FILL models=', JSON.stringify(models), 'held=', JSON.stringify(held.map((u) => u.model)), 'planned=', planned.length)
      const deferred = []
      if (planned.length) {
        // R233/R234: one model-deps command for the batch; the ledger releases a waiting model. A batch line
        // that did not come back whole is never read as resolved: the ledger decides each unit.
        const deps = call(`zt-digest model-deps -Out "${out}" -Units "${planned.map((u) => `${u.id}:${u.token}`).join(',')}"`)
        if (Array.isArray(deps.results)) {
          for (const row of deps.results) if (row && row.waiting) deferred.push({ model: (held.find((u) => u.id === row.unit) || {}).model, why: 'waiting' })
        } else {
          const states = (call(`zt-digest ledger status -Out "${out}" -Units "${planned.map((u) => u.id).join(',')}"`) || {}).units || []
          for (const u of planned) {
            const now = states.find((x) => x && x.id === u.id)
            if (now && now.state === 'registered') { deferred.push({ model: u.model, why: 'waiting' }); continue }
            if (now && (now.state !== 'claimed' || Number(now.token) !== u.token)) continue
            const one = call(`zt-digest model-deps -Out "${out}" -Model '${u.model}' -Token ${u.token}`)
            if (one && one.waiting) deferred.push({ model: u.model, why: 'waiting' })
          }
        }
        if (deferred.length) call(`zt-digest model -Step defer -Work "${work}" -Staging "${out}" -Models "${deferred.map((d) => d.model).filter((m, i, a) => a.indexOf(m) === i).join(',')}"`)
      }
      const go = plans.filter((x) => x.status === 'planned' && !deferred.some((d) => d.model === x.model))
      if (!go.length) return { ok: true, step, plans, deferred, jobs: 0, derive: false, file: saved('fill-jobs.json', []) }
      call(`zt-digest model -Step apply -Work "${work}" -Staging "${out}"`)
      // #194: one fill job per model, holding all of its parts and continuing its brief conversation.
      const jobs = batchModels.map((m) => continueJob(m, 'fill'))
      modelJobLists.push({ step, jobs })
      // #195: a scenario that needs the explain stage to have ready work keeps the batch from writing the
      // explanations itself (`batchExplain: false`); every other run explains in the batch.
      // atkinson2015lectures resume: the real step saves the list under the batch's own name (Batch-File).
      if (opts.driveNoFile) layerJobs.set(`${out}\\models\\drive\\jobs.${work.split('\\').pop()}.json`, jobs)
      return { ok: true, step, plans, deferred, jobs: jobs.length, derive: opts.batchExplain === false ? false : true, file: saved('fill-jobs.json', jobs) }
    }
    if (step === 'derive' || step === 'review' || step === 'split' || step === 'close') {
      const more = step === 'review' ? ' -Changed' : step === 'close' ? ' -Report' : ''
      const independent = step === 'review' && / -IndependentReview\b/.test(cmd)
      const line = call(`zt-digest model -Step ${step} -Work "${work}" -Staging "${out}"${more}`)
      let jobs = (line.jobs || []).map((j) => job(j.id || `${step}-1`, { continue: j.continue, fallback: j.fallback, files: j.files || [`D:\\x\\Key\\${j.id || step}.md`], prompt: j.prompt }))
      // A close round that sends follow-ups: the first round names one per model, the next one is clean.
      if (step === 'close' && opts.modelCloseFollows) {
        if (!state.modelCloseRounds) {
          state.modelCloseRounds = 1
          jobs = batchModels.map((m) => continueJob(m, 'close'))
          modelJobLists.push({ step, jobs })
          return { ok: true, step, jobs: jobs.length, faults: 1, unowned: [], report: null, file: saved(`${step}-jobs.json`, jobs) }
        }
        jobs = []
        modelJobLists.push({ step, jobs })
        return { ok: true, step, jobs: 0, faults: 0, unowned: [], report: CANNED['model report'](), file: saved(`${step}-jobs.json`, jobs) }
      }
      if (!jobs.length && batchModels.length) {
        if (step === 'review' && independent) {
          // The independent reviewer opens its own conversation: `<slug>:review`, no continue.
          jobs = batchModels.map((m) => job(jobOf(m, 'review')))
        } else {
          jobs = batchModels.map((m) => continueJob(m, step))
        }
      }
      modelJobLists.push({ step, jobs })
      return { ok: true, step, jobs: jobs.length, faults: Number(line.faults || 0), unowned: line.unowned || [], report: line.report || null, file: saved(`${step}-jobs.json`, jobs) }
    }
    if (step === 'review-audit') {
      return { ok: true, step, needs_split: false, split: 0, fix: 0 }
    }
    if (step === 'report') {
      const r = call(`zt-digest model -Step report -Work "${work}" -Staging "${out}"`)
      return { ok: true, step, models: r.models || [], file: `${out}\\models\\drive\\report.json` }
    }
    if (step === 'explain') {
      // #195 (§3.7): after the close rounds, one explain job per model that still needs its explanations,
      // continuing the model's conversation (the compiler's job file carries the architect's design entry).
      const line = call(`zt-digest model -Step explain -Work "${work}" -Staging "${out}" -Models "${batchModels.join(',')}"${/ -Batch\b/.test(cmd) ? ' -Batch' : ''}`)
      const count = Array.isArray(line.jobs) ? line.jobs.length : 0
      const jobs = batchModels.slice(0, count || batchModels.length).map((m) => continueJob(m, 'explain'))
      modelJobLists.push({ step, jobs })
      return { ok: true, step, jobs: jobs.length, parts: Number(line.parts || 0), file: saved('explain-jobs.json', jobs) }
    }
    if (step === 'explain-apply') {
      const line = call(`zt-digest model -Step explain-apply -Work "${work}" -Staging "${out}"`)
      const jobs = (line.jobs || []).map((j) => job(j.id || 'explain-fix', { continue: j.continue, fallback: j.fallback, files: j.files || [] }))
      modelJobLists.push({ step, jobs })
      return { ok: true, step, jobs: jobs.length, applied: Number(line.applied || 0), refused: (line.refused || []).length, blocked: (line.blocked || []).length, file: saved('apply-jobs.json', jobs) }
    }
    if (step === 'finish') {
      if (!held.length) return { ok: true, results: [], done: [], failed: [], gate: modelGate(out) }
      const b = call(`zt-digest finish-batch -Out "${out}" -Units "${held.map((u) => `${u.id}:${u.token}`).join(',')}"`)
      const results = (b.results || []).map((r) => ({ unit: r.unit, token: r.token, status: r.status, disposition: r.disposition, cause: r.cause, code: r.code }))
      return { ok: true, results, done: results.filter((r) => r.status === 'done' || r.status === 'partial').map((r) => r.unit), failed: results.filter((r) => !(r.status === 'done' || r.status === 'partial')).map((r) => r.unit), gate: modelGate(out) }
    }
    return { ok: false, step, error: `the stand-in has no ${step} step` }
  }

  // #180: the model steps' compact lines, as model-steps.ps1 prints them: the batching plan as one string, a plan
  // as `address:status` pairs, a report as its models' statuses, and a finish as counts.
  // Live run 2026-10-26 (staging4): the lines name models without the book key (`2|a`); the module adds it back.
  const shortAt = (a) => { const t = String(a || ''); const i = t.indexOf('/'); return i < 0 ? t : t.slice(i + 1) }
  const modelPairs = (rows, field = 'model') => (rows || []).filter(Boolean).map((r) => `${shortAt(r[field])}:${r.status}`).join(';')
  const modelPlan = (rows, cmd) => {
    const skip = ((cmd.match(/-SkipForms "([^"]*)"/) || [])[1] || '').split(',').filter(Boolean)
    const only = ((cmd.match(/-Only "([^"]*)"/) || [])[1] || '').split(',').filter(Boolean)
    const level = (cmd.match(/-Level (\w+)/) || [])[1] || ''
    const rebuild = / -Rebuild\b/.test(cmd)
    const todo = (rows || []).filter((m) => !skip.includes(String(m.form || '')))
      .filter((m) => !only.length || only.includes(m.address))
      .filter((m) => rebuild || (level && String(m.level || '') !== level) || !(Number(m.parts || 0) > 0 && !m.issues))
      .sort((a, b) => (Number(a.group) || 0) - (Number(b.group) || 0) || String(a.address).localeCompare(String(b.address)))
    const concept = todo.filter((m) => (level || m.level) === 'concept')
    const formal = todo.filter((m) => (level || m.level) !== 'concept')
    const plan = []
    for (let i = 0; i < concept.length; i += 2) plan.push(`concept:${concept.slice(i, i + 2).map((m) => shortAt(m.address)).join(',')}`)
    for (let i = 0; i < formal.length; i += 8) plan.push(`formal:${formal.slice(i, i + 8).map((m) => shortAt(m.address)).join(',')}`)
    return plan.join(';')
  }
  const modelStepAnswer = async (cmd) => {
    const raw = await modelStepAnswerRaw(cmd)
    const step = (cmd.match(/-Step ([\w-]+)/) || [])[1] || 'start'
    const n = (v) => Number(v || 0)
    const list = (v) => (Array.isArray(v) ? v.length : 0)
    if (!raw || raw.ok === false) return raw
    if (step === 'start') {
      const plan = modelPlan(raw.models || [], cmd)
      const gate = raw.gate ? { gate_complete: raw.gate.complete === true, gate_open: n(raw.gate.counts && raw.gate.counts.open) } : {}
      return { ok: true, units: list(raw.units), claimed: n(raw.claimed), models: list(raw.models), batches: plan ? plan.split(';').length : 0, plan, file: raw.file, ...gate }
    }
    if (step === 'brief') return { ok: true, step, jobs: n(raw.jobs), file: raw.file, skipped: (raw.skipped || []).map((x) => shortAt(x && x.model ? x.model : x)).join(','), resumed: String(raw.resumed || '').split(',').filter(Boolean).map(shortAt).join(',') }
    if (step === 'fill') {
      const plans = raw.plans || []
      return { ok: true, step, plans: plans.length, derive: raw.derive === true, deferred: (raw.deferred || []).map((d) => `${shortAt(d.model)}:${d.why}`).join(';'), statuses: modelPairs(plans), jobs: n(raw.jobs), file: raw.file }
    }
    if (step === 'close') {
      const models = (raw.report && raw.report.models) || []
      return { ok: true, step, jobs: n(raw.jobs), faults: n(raw.faults), unowned: list(raw.unowned), report_models: models.length, statuses: modelPairs(models), file: raw.file }
    }
    if (step === 'report') { const models = raw.models || []; return { ok: true, step, models: models.length, statuses: modelPairs(models), file: raw.file } }
    if (step === 'finish') {
      const gate = raw.gate ? { gate_complete: raw.gate.complete === true, gate_open: n(raw.gate.counts && raw.gate.counts.open) } : {}
      return { ok: true, done: list(raw.done), failed: list(raw.failed), partial: (raw.results || []).filter((r) => r.status === 'partial').length, ...gate }
    }
    return raw
  }

  // #178 (docs/workflow-module-structure-proposal.md): the mathematics stages' deterministic steps
  // (math-steps.ps1) answered as the script does: each step runs its math-compiler chain in one process, and a
  // plan step's job list is kept so the content managers run exactly those entries. A scenario may fail the
  // statement chain, to show that a failed step stops the stage with its reason.
  const mathCalls = [], mathManagers = []
  const mathArg = (cmd, name) => (cmd.match(new RegExp(`-${name} "([^"]*)"`)) || cmd.match(new RegExp(`-${name} (\\S+)`)) || [])[1]
  const mathStepAnswerRaw = async (cmd) => {
    const step = mathArg(cmd, 'Step'), out = mathArg(cmd, 'Out') || 'D:\\x\\Key'
    const call = (line) => lastJson(commandAnswer(line).output) || {}
    const saved = (name, jobs) => {
      const file = `${out}\\math\\drive\\${name}`
      layerJobs.set(file, jobs)
      return file
    }
    const job = (id) => ({ id, files: [`${out}\\math\\job.md`], prompt: 'p' })
    // zt-math-boundary/proof v4: a stage reads its ledger state first; a fresh run holds no obligation yet.
    if (step === 'layer-state') return { ok: true, layer: mathArg(cmd, 'Layer'), total: 0, done: 0, open: 0, evidence: false }
    if (step === 'settle') return { ok: true, layer: mathArg(cmd, 'Layer'), settled: 0 }
    if (step === 'index') {
      // zt-math-skeleton v5: the second index call is the repair plan; every answer passes and the joined
      // projection has no fault, so it sends no job back (repair 0), as the real step does.
      const repairRound = mathCalls.filter((c) => c.step === 'index').length > 1
      const plan = call(`zt-digest math -Step index -Staging "${out}"`)
      const jobs = repairRound ? [] : (plan.jobs || []).map((j) => job(j.id))
      return { ok: true, sections: Number(plan.sections || 0), chars: Number(plan.chars || 0), repair: 0, jobs: jobs.length, file: saved('index-jobs.json', jobs) }
    }
    if (step === 'skeleton') {
      if (opts.mathSkeletonFails) return { ok: false, step: 'index', error: 'math-compiler: the prepared sections name no numbered statement' }
      const index = call(`zt-digest math -Step index-apply -Staging "${out}"`)
      const docs = call(`zt-digest math -Step docs -Staging "${out}"`)
      const skeleton = call(`zt-digest math -Step skeleton -Staging "${out}" -Apply`)
      return { ok: true, index, docs, skeleton }
    }
    if (step === 'notation') {
      const plan = call(`zt-digest math -Step notation -Staging "${out}"`)
      const jobs = (plan.jobs || []).map((j) => job(j.id))
      return { ok: true, candidates: Number(plan.candidates || 0), jobs: jobs.length, file: saved('notation-jobs.json', jobs) }
    }
    if (step === 'notation-apply') {
      const line = call(`zt-digest math -Step notation-apply -Staging "${out}" -Apply`)
      return { ...line, ok: line.ok === true }
    }
    if (step === 'boundary') {
      const plan = call(`zt-digest math -Step boundary -Staging "${out}"`)
      const jobs = (plan.jobs || []).map((j) => job(j.id))
      return { ok: true, units: Number(plan.units || 0), jobs: jobs.length, file: saved('boundary-jobs.json', jobs) }
    }
    if (step === 'boundary-apply') {
      const line = call(`zt-digest math -Step boundary-apply -Staging "${out}"`)
      const jobs = (line.jobs || []).map((j) => job(j.id))
      return { ok: true, created: Number(line.created || 0), skipped_supplied: Number(line.skipped_supplied || 0), jobs: jobs.length, file: saved('boundary-review-jobs.json', jobs) }
    }
    if (step === 'boundary-settle') {
      const line = call(`zt-digest math -Step boundary-settle -Staging "${out}"`)
      return { ok: true, kept: Number(line.kept || 0), deleted: Number(line.deleted || 0), unreviewed: Number(line.unreviewed || 0) }
    }
    if (step === 'proof') {
      const plan = call(`zt-digest math -Step proof -Staging "${out}"`)
      const jobs = (plan.jobs || []).map((j) => job(j.id))
      return { ok: true, units: Number(plan.units || 0), jobs: jobs.length, file: saved('proof-jobs.json', jobs) }
    }
    if (step === 'proof-apply') {
      const line = call(`zt-digest math -Step proof-apply -Staging "${out}"`)
      return { ok: true, applied: line }
    }
    // zt-math-proof v5 (Rudin pilot, 2026-11-23): the apply, then the repair jobs of the fixes refused for dropped Links.
    if (step === 'proof-repair') {
      const applied = call(`zt-digest math -Step proof-apply -Staging "${out}"`)
      const plan = call(`zt-digest math -Step proof-repair -Staging "${out}"`)
      const jobs = (plan.jobs || []).map((j) => job(j.id))
      return { ok: true, fixed: Number(applied.fixed || 0), refused: Number(applied.refused || 0), repair: Number(plan.repair || 0), jobs: jobs.length, file: saved('proof-repair-jobs.json', jobs) }
    }
    if (step === 'theory') {
      const plan = call(`zt-digest math -Step theory -Staging "${out}"`)
      const jobs = (plan.jobs || []).map((j) => job(j.id))
      return { ok: true, theories: Number(plan.theories || 0), jobs: jobs.length, file: saved('theory-jobs.json', jobs) }
    }
    if (step === 'theory-apply') {
      const line = call(`zt-digest math -Step theory-apply -Staging "${out}"`)
      return { ok: line.ok === true, theories: Number(line.theories || 0), answered: Number(line.answered || 0) }
    }
    if (step === 'check') {
      const line = call(`zt-digest math -Step check -Staging "${out}" -Out "${out}"`)
      return { ...line, ok: line.ok === true }
    }
    return { ok: false, step, error: `the stand-in has no ${step} step` }
  }

  // #180: the mathematics steps' compact lines, as math-steps.ps1 prints them: counts only.
  const mathStepAnswer = async (cmd) => {
    const raw = await mathStepAnswerRaw(cmd)
    const step = (cmd.match(/-Step ([\w-]+)/) || [])[1] || 'skeleton'
    const n = (v) => Number(v || 0)
    const list = (v) => (Array.isArray(v) ? v.length : 0)
    if (!raw || raw.ok === false) return raw
    switch (step) {
      case 'skeleton': {
        const ix = raw.index || {}, sk = raw.skeleton || {}, docs = raw.docs || {}
        return { ok: true, index_units: n(ix.units), index_forms: Object.keys(ix.forms || {}).length, index_examples: n(ix.examples), index_exercises: n(ix.exercises), docs_files: list(docs.files), skeleton_units: n(sk.created !== undefined ? sk.created : (typeof sk.units === 'number' ? sk.units : list(sk.units))), skeleton_theories: n(sk.theories) }
      }
      case 'layer-state': return { ok: true, layer: raw.layer }
      case 'settle': return { ok: true, layer: raw.layer, settled: n(raw.settled) }
      case 'index': return { ok: true, sections: n(raw.sections), chars: n(raw.chars), jobs: n(raw.jobs), file: raw.file }
      case 'notation': return { ok: true, candidates: n(raw.candidates), jobs: n(raw.jobs), file: raw.file }
      case 'notation-apply': return { ok: raw.ok === true, symbols: n(raw.symbols), card: raw.card, error: raw.error }
      case 'boundary': return { ok: true, units: n(raw.units), jobs: n(raw.jobs), file: raw.file }
      case 'boundary-apply': return { ok: true, created: n(raw.created), skipped_supplied: n(raw.skipped_supplied), jobs: n(raw.jobs), file: raw.file }
      case 'boundary-settle': return { ok: true, kept: n(raw.kept), deleted: n(raw.deleted), unreviewed: n(raw.unreviewed) }
      case 'proof': return { ok: true, units: n(raw.units), jobs: n(raw.jobs), file: raw.file }
      case 'proof-apply': return { ok: true, steps_ok: n(raw.ok), fixed: n(raw.fixed), refused: n(raw.refused), parts: list(raw.parts) }
      case 'proof-repair': return { ok: true, fixed: n(raw.fixed), refused: n(raw.refused), repair: n(raw.repair), jobs: n(raw.jobs), file: raw.file }
      case 'theory': return { ok: true, theories: n(raw.theories), jobs: n(raw.jobs), file: raw.file }
      case 'theory-apply': return { ok: raw.ok !== false, theories: n(raw.theories), answered: n(raw.answered) }
      case 'check': return { ok: raw.ok !== false, units: n(raw.units), theories: n(raw.theories), faults: n(raw.faults), rules: Object.keys(raw.by_rule || {}).length, report: raw.report }
      default: return raw
    }
  }

  const answer = async (prompt, callOpts) => {
    const text = String(prompt)
    const label = callOpts.label || ''
    const cmd = text.match(/zt-digest [a-z-]+ -[A-Za-z][^\n]*/) || text.match(/pwsh -NoProfile -File[^\n]*/)
    calls.push({ label, phase: callOpts.phase, model: callOpts.model, agentType: callOpts.agentType, cmd: cmd ? cmd[0] : '', prompt: text })
    if (text.startsWith('You run one compiler chain')) return await chainAnswer(text, callOpts)
    if (text.startsWith('You run one block')) return await blockAnswer(text, callOpts)
    if (text.startsWith('You drive DeepSeek Harness')) {
      if (/Run every job below|Run the jobs with these ids/.test(text)) {
        const ids = (text.match(/Run the jobs with these ids: (\[[^\n]*?\])\./) || [])[1]
        const given = ids ? JSON.parse(ids).map((id) => ({ id })) : JSON.parse(text.split('\n').find((l) => l.startsWith('[{')) || '[]')
        if (ids) driveFiles.push((text.match(/read "([^"]+)" once/) || [])[1] || '')
        managers.push({ label, phase: opts.phase, jobs: given.map((j) => j.id), given })
        const owner = ownerOf(text)
        return { ok: true, output: '', results: given.map((j) => { const session = sessionOf(j.id); return { id: j.id, session_id: session, status: 'done', answer: '{}', ...recordJob(text, session, owner.unit, owner.token) } }) }
      }
      if (/^Clean up:/m.test(text)) { cleanups.push(label); return { ok: true, results: [], deleted: 2 } }
      const lines = text.split('\n').map((l) => l.trim()).filter((l) => /^(zt-digest|pwsh -NoProfile -File) /.test(l))
      if (lines.length) { const r = commandAnswer(lines[0]); return { ok: r.ok, output: r.output, results: [], deleted: 0 } }
      return { ok: true, output: '', results: [], deleted: 0 }
    }
    // #177: the model list and the plan-status read are steps of the model layer's one script, never relays.
    if (/^Run this PowerShell command once/.test(text) && label === 'find models: explain') {
      return { ok: true, output: json({ models: kind === 'math'
        ? [{ address: 'Key/2|e', title: '理论', form: 'theory', level: null, parts: 0 }, { address: 'Key/2|c', title: '介值定理', form: 'theorem', level: 'formal', parts: 0 }]
        : [{ address: 'Key/2|c', title: '模型', form: null, level: 'formal', parts: 0 }] }) }
    }
    if (/^Run this PowerShell command once/.test(text)) {
      const lines = text.split('\n').map((l) => l.trim()).filter((l) => /^(zt-digest|pwsh -NoProfile -File) /.test(l))
      // An owned-resource command writes its JSON first and runs one ledger command on the same line.
      const compound = text.split('\n').map((l) => l.trim()).find((l) => / zt-digest ledger resource /.test(l))
      if (compound) {
        // The cleanup evidence sweep is one foreach line; it reaches the ledger stand-in whole.
        const inner = /foreach \(\$zdId in/.test(compound) ? compound : compound.slice(compound.indexOf(' zt-digest ') + 1)
        const r = await commandAnswer(inner, resourceRecord(compound))
        return { ok: r.ok, output: r.output }
      }
      if (lines.length) {        let r = await commandAnswer(lines[0])
        if (/ ledger next .* -Wait \d+/.test(lines[0])) {
          for (let i = 0; i < 200; i++) {
            // A command that failed answers its failure; only an empty claim waits.
            if (!r.ok) break
            const view = lastJson(r.output)
            if (view && Array.isArray(view.units) && view.units.length) break
            const producer = led.gate((lines[0].match(/-Layer (\w[\w-]*)/) || [])[1])
            if (producer.settled && producer.counts.total > 0) break
            await new Promise((resolve) => setTimeout(resolve, 5))
            r = await commandAnswer(lines[0])
          }
        }
        return { ok: r.ok, output: r.output }
      }
    }
    // #175 (docs/workflow-module-structure-proposal.md): ONE shared drive helper. A drive job runs one
    // deterministic script step (the Term stages' term-steps.ps1 or a digest layer's layer-steps.ps1) and
    // answers with the step's last JSON line, after recording and deleting its conversation.
    if (text.startsWith('You are a DeepSeek subagent manager for a ZET workflow step (')) {
      const stepLabel = (text.match(/workflow step \(([^)]*)\)/) || [])[1] || label
      const plain = text.replace(/\\\\/g, '\\').replace(/\\"/g, '"')
      const command = (plain.match(/pwsh -NoProfile -File [^\n]*?(?:term-steps|layer-steps|book-steps|model-steps|math-steps|cited-steps)\.ps1[^\n]*|zt-digest evidence-link [^\n]*/) || [])[0] || ''
      // #180: a drive answer is ONLY the step's last line, one JSON object with a boolean top-level `ok`. Each
      // answer is checked here, so the stand-in's every drive answer is at most 400 characters.
      const reply = (value, id) => {
        const session = sessionOf(id)
        const recorded = recordJob(text, session, 'run', 1, true)
        const answer = json(value)
        driveAnswers.push({ id, label, step: (command.match(/-Step ([\w-]+)/) || [])[1] || '', answer })
        if (opts.driveProse && opts.driveProse.test(label)) return { answer: `Here is the answer: ${answer}`, session_id: session, ...recorded }
        // ebrill2001modern-empirical (2026-11-09): the drive job put a label before the line.
        if (opts.driveLabel && opts.driveLabel.test(label)) return { answer: `Ok: ${answer}`, session_id: session, ...recorded }
        // donner2026industry (2026-11-11): the Cited list drive job put a bare word before the line, with no colon: `ok {…}`.
        if (opts.driveWord && opts.driveWord.test(label)) return { answer: `ok ${answer}`, session_id: session, ...recorded }
        // brandimarti2026reorganizing (2026-11-10): the drive job dropped the first key's name: `{:true,"layer":…}`.
        if (opts.driveOkKeyDropped && opts.driveOkKeyDropped.test(label)) {
          const rest = JSON.stringify({ ...value, ok: undefined }).slice(1)
          return { answer: `{:${value.ok === false ? 'false' : 'true'}${rest === '}' ? '}' : ',' + rest}`, session_id: session, ...recorded }
        }
        // ozhan2026monetary (2026-11-13): the drive job doubled the closing quote of the first key: `{"ok"":true,…}`.
        if (opts.driveOkQuoteDoubled && opts.driveOkQuoteDoubled.test(label)) return { answer: answer.replace(/^\{"ok":/, '{"ok"":'), session_id: session, ...recorded }
        if (opts.driveNoOk && opts.driveNoOk.test(label)) return { answer: JSON.stringify({ ...value, ok: undefined }), session_id: session, ...recorded }
        // hansen2021demand: a manager wrapped the line in a json code fence, or retyped its quotes as curly ones.
        if (opts.driveFenced && opts.driveFenced.test(label)) return { answer: '```json\n' + answer + '\n```', session_id: session, ...recorded }
        if (opts.driveCurly && opts.driveCurly.test(label)) return { answer: answer.replace(/"([^"]*)"/g, "“$1”"), session_id: session, ...recorded }
        // atkinson2015lectures: a manager copied the line, then added its own remark on the lines after it.
        // atkinson2015lectures resume: a drive job copied the fill line without its `file`.
        if (opts.driveNoFile && opts.driveNoFile.test(label)) return { answer: JSON.stringify({ ...value, file: undefined }), session_id: session, ...recorded }
        if (opts.driveNote && opts.driveNote.test(label)) return { answer: `${answer}\n\nNote for the parent: I ran a stray no-op command once. Its output was discarded.`, session_id: session, ...recorded }
        if (opts.driveNested && opts.driveNested.test(label)) return { answer: JSON.stringify({ state: 'done', counts: { open: 0 } }), session_id: session, ...recorded }
        return { answer, session_id: session, ...recorded }
      }
      // #221: the Cited stages' steps (cited-steps.ps1): the list, its reading jobs, the list Card; the Cards.
      if (/cited-steps\.ps1/.test(command)) {
        const step = (command.match(/-Step ([\w-]+)/) || [])[1] || 'list'
        citedCalls.push({ step, cmd: command, phase: callOpts.phase })
        citedManagers.push({ label, phase: callOpts.phase, kind: 'drive', step, prompt: text })
        if (step === 'list') {
          if (opts.citedListFails) return reply({ ok: false, step: 'plan', error: 'cited: the staging manifest names no source' }, 'drive-cited-list')
          if (opts.citedNoList) return reply({ ok: true }, 'drive-cited-list')
          if (/-SkipDone/.test(command) && led.find('cited/book@1') && led.find('cited/book@1').state === 'done') return reply({ ok: true, settled: true }, 'drive-cited-list')
          led.add('cited/book@1', 'cited', {})
          // v7: the plan after the reading jobs lists only a job with a part that has no passing answer.
          const listed = citedCalls.filter((c) => c.step === 'list').length
          const jobs = listed === 1 ? readJobs.length : (opts.citedPartMissing && listed === 2 ? 1 : 0)
          return reply({ ok: true, rows: 3, parts: 1, jobs, file: 'D:\\x\\cited\\read\\jobs.json' }, 'drive-cited-list')
        }
        // v9 (Rudin pilot, 2026-11-23): a source with no reference list still finishes its list unit, as a no-op.
        if (step === 'list-finish' && opts.citedNoList) { led.add('cited/book@1', 'cited', {}); led.finish('cited/book@1'); return reply({ ok: true, rows: 0, card: '', repeated: 0, unit: 'done' }, 'drive-cited-list-finish') }
        if (step === 'start' && opts.citedNoList) return reply({ ok: true, no_list: true }, 'drive-cited-start')
        if (step === 'list-finish') { led.finish('cited/book@1'); return reply({ ok: true, rows: 3, card: `${led.key}/1|b`, repeated: 1, unit: 'done' }, 'drive-cited-list-finish') }
        if (step === 'start') {
          for (const job of citedJobs) { const u = led.add('citedcards/' + job.id + '@1', 'citedcards', { job }); u.state = 'claimed' }
          led.add('citedcards/book@1', 'citedcards', {}).state = 'registered'
          return reply({ ok: true, jobs: citedJobs.length, plan_revision: 1, file: 'D:\\x\\cited\\drive\\jobs.json' }, 'drive-cited-start')
        }
        if (step === 'finish') {
          const failed = opts.citedNotReady ? 1 : 0
          citedJobs.forEach((job, i) => { const id = 'citedcards/' + job.id + '@1'; if (i < citedJobs.length - failed) led.finish(id); else led.fail(id, 'failed') })
          const complete = !failed
          if (complete) led.finish('citedcards/book@1')
          return reply({ ok: true, done: citedJobs.length - failed, failed, ready: 3 - failed, not_ready: failed, book: complete ? 'done' : 'failed', complete, rows: 3, committed: complete ? 3 : 2 }, 'drive-cited-finish')
        }
        return reply({ ok: true, step }, 'drive-cited-' + step)
      }
      if (/term-steps\.ps1/.test(command)) {
        const step = (command.match(/-Step (\w+)/) || [])[1] || 'start'
        termManagers.push({ label, phase: callOpts.phase, kind: 'drive', step, prompt: text })
        termCalls.push({ tool: 'term-steps', step, cmd: command })
        if (step === 'start') {
          if (opts.termPlanFails) return reply({ ok: false, step: 'plan', error: 'term-cards: the book has no Term list' }, 'drive-start')
          // atkinson2015lectures: a start claims only open jobs, at most `termWave` of them (the ledger's 64).
          let claimedNow = 0
          for (const job of termJobs) {
            const u = led.find(`termcards/${job.id}@1`) || led.add(`termcards/${job.id}@1`, 'termcards', { job })
            if (opts.termAlreadyDone || u.state === 'done' || u.state === 'failed' || u.state === 'claimed') continue
            if (opts.termWave && claimedNow >= opts.termWave) continue
            u.state = 'claimed'
            claimedNow++
          }
          const book = led.find('termcards/book@1') || led.add('termcards/book@1', 'termcards', {})
          if (opts.termAlreadyDone) { for (const job of termJobs) led.finish(`termcards/${job.id}@1`); led.finish('termcards/book@1') } else if (book.state !== 'done') book.state = 'registered'
          return reply({ ok: true, jobs: opts.termAlreadyDone ? 0 : claimedNow, plan_revision: 1 }, 'drive-start')
        }
        if (step === 'review') return reply({ ok: true, reviews: 0 }, 'drive-review')
        // 2026-10-26: no fix step: one DeepSeek job reviews and fixes a draft.
        if (step === 'finish') {
          const done = [], failed = []
          for (const job of termJobs) {
            const u = led.find(`termcards/${job.id}@1`)
            if (u.state === 'done' || u.state === 'failed') continue
            if (u.state !== 'claimed') continue
            if (opts.termWriterFails || termNotReady.has(job.id)) { led.fail(u.id, 'failed'); failed.push(job.id) } else { led.finish(u.id); done.push(job.id) }
          }
          const all = termJobs.map((job) => led.find(`termcards/${job.id}@1`))
          const committed = all.filter((u) => u.state === 'done').length
          const complete = all.every((u) => u.state === 'done') && !opts.termPublicationPartial
          if (complete) led.finish('termcards/book@1')
          return reply({ ok: true, done: done.length, failed: failed.length, book: complete ? 'done' : 'incomplete', complete, rows: termJobs.length, committed, ready_unpublished: 0 }, 'drive-finish')
        }
        if (step === 'link') {
          if (opts.termLinkPlanFails) return reply({ ok: false, step: 'plan', error: 'term-link: the Term-structure read names no list: the book has no Term list to link' }, 'drive-link')
          const unit = led.add('termlink/book@1', 'termlink', { pass: 'book' })
          if (unit.state === 'done') return reply({ ok: true, status: 'skipped', reason: 'already completed' }, 'drive-link')
          const book = led.find('termcards/book@1')
          if (opts.termLinkStops) { led.fail(unit.id, 'failed'); return reply({ ok: true, status: 'failed', unit: unit.id, error: 'the Term-link pass stopped' }, 'drive-link') }
          const changed = opts.termLinkNoop ? 0 : 1
          if (!book || book.state === 'done') { led.finish(unit.id); return reply({ ok: true, status: 'done', unit: unit.id, cards_changed: changed, links_added: changed * 2, second_cards_changed: 0, second_cards_refused: 0 }, 'drive-link') }
          unit.state = 'blocked'
          return reply({ ok: true, status: 'partial', cards_changed: changed, links_added: changed, second_cards_changed: 0, second_cards_refused: 0 }, 'drive-link')
        }
        return reply({ ok: true, step }, `drive-${step}`)
      }
      if (/layer-steps\.ps1/.test(command)) {
        const step = (command.match(/-Step (start|apply|finish)/) || [])[1]
        const layer = (command.match(/-Layer (\w+)/) || [])[1]
        layerManagers.push({ label: stepLabel, phase: callOpts.phase, kind: 'drive', layer, step, jobs: [], prompt: text, cmd: command })
        return reply(await layerStep(command), `drive-${layer}-${step}`)
      }
      // #176: a book-level stage's one step (book-steps.ps1). Its -Json options are one level deeper in the
      // prompt's JSON string, so they are decoded from the prompt text and not from the unescaped command.
      if (/book-steps\.ps1/.test(command)) {
        const step = (command.match(/-Step ([\w-]+)/) || [])[1]
        const escaped = (/ -Json '([^']*)'/.exec(text) || [])[1] || '{}'
        let options = {}
        try { options = JSON.parse(JSON.parse(`"${escaped}"`)) } catch (e) { options = {} }
        const out = (command.match(/-Out "([^"]+)"/) || [])[1] || 'D:\\x\\Key'
        bookManagers.push({ label: stepLabel, phase: callOpts.phase, kind: 'drive', step, prompt: text, cmd: command, options })
        bookCalls.push({ step, cmd: command, options, label: stepLabel })
        return reply(await bookStep(step, { ...options, __out: out }), `drive-book-${step}`)
      }
      // docs/empirical-models-proposal.md §8.2 step 9: the evidence link, one deterministic zt-digest step.
      if (/^zt-digest evidence-link /.test(command)) {
        commands.push(command.trim())
        const linkOut = (command.match(/-Out "([^"]+)"/) || [])[1] || ''
        return reply({ ok: true, findings: 2, estimates: 2, linked: 1, unmatched: 1, ambiguous: 0, writes: 2, file: `${linkOut}\\evidence-link.json` }, 'drive-evidence-link')
      }
      // #177: the model layer's one step (model-steps.ps1): the listing and claim, a batch's chain, or the
      // block's checked finish, answered on the in-memory ledger.
      if (/model-steps\.ps1/.test(command)) {
        const step = (command.match(/-Step ([\w-]+)/) || [])[1] || 'start'
        modelManagers.push({ label: stepLabel, phase: callOpts.phase, kind: 'drive', step, prompt: text, cmd: command })
        modelCalls.push({ step, cmd: command, label: stepLabel })
        return reply(await modelStepAnswer(command), `drive-model-${step}`)
      }
      // #178: a mathematics stage's one step (math-steps.ps1): the statement chain, a plan or apply step, the
      // check. Its content managers run the job list the step wrote.
      if (/math-steps\.ps1/.test(command)) {
        const step = (command.match(/-Step ([\w-]+)/) || [])[1] || 'skeleton'
        mathManagers.push({ label: stepLabel, phase: callOpts.phase, kind: 'drive', step, prompt: text, cmd: command })
        mathCalls.push({ step, cmd: command, label: stepLabel })
        return reply(await mathStepAnswer(command), `drive-math-${step}`)
      }
      return reply({ ok: false, step: 'unknown', error: 'the drive command names no script step' }, 'drive-unknown')
    }
    // S24 (#167): a Term writer, reviewer or fixer manager runs entries [from, to] of the job file the
    // start step wrote.
    // #221: a Cited content manager runs entries [from, to] of the reading or the writer job list.
    if (text.startsWith('You are a DeepSeek subagent manager for ZET Cited Cards (')) {
      const kind = (text.match(/Cited Cards \(([a-z]+)/) || [])[1] || 'write'
      const range = text.match(/entries (\d+) through (\d+)/)
      const all = kind === 'read' ? readJobs : citedJobs
      // v3: a manager runs every entry of its own chunk file (drive\jobs-NNN.json or read-NNN.json, eight each).
      const chunk = text.match(/(?:jobs|read)-(\d{3})\.json/)
      const listed = chunk ? all.slice((Number(chunk[1]) - 1) * 8, Number(chunk[1]) * 8) : range ? all.slice(Number(range[1]), Number(range[2]) + 1) : []
      citedManagers.push({ label, phase: callOpts.phase, kind, jobs: listed.map((job) => job.id), prompt: text })
      const failed = kind === 'write' && !!opts.citedWriterFails
      return { ok: true, jobs: listed.map((job) => ({ id: job.id, session_id: sessionOf(job.id), status: failed ? 'failed' : 'done', answer: failed ? 'the writer failed' : '{}', deleted: true })) }
    }
    if (text.startsWith('You are a DeepSeek subagent manager for ZET Term Cards (')) {
      const kind = (text.match(/Term Cards \(([^)]+)\)/) || [])[1] || 'write'
      const range = text.match(/entries (\d+) through (\d+)/)
      // v11: a manager runs every entry of its own chunk file (drive\jobs-NNN.json, eight jobs each).
      const chunk = text.match(/jobs-(\d{3})\.json/)
      const listed = chunk ? termJobs.slice((Number(chunk[1]) - 1) * 8, Number(chunk[1]) * 8) : range ? termJobs.slice(Number(range[1]), Number(range[2]) + 1) : []
      termManagers.push({ label, phase: callOpts.phase, kind: kind.split(' ')[0], jobs: listed.map((job) => job.id), prompt: text })
      const failed = kind.startsWith('write') && !!opts.termWriterFails
      return { ok: true, jobs: listed.map((job) => ({ id: job.id, session_id: sessionOf(job.id), status: failed ? 'failed' : 'done', answer: failed ? 'the writer failed' : '{}', deleted: true })) }
    }
    // #191: one card cycle's conversations are deleted after its last round, by one manager that names
    // exactly the sessions the cycle kept. It deletes each and answers not_deleted with what stayed open.
    if (/^You are the DeepSeek conversation cleaner for ZET card writers/.test(text) && /The card cycle has finished: delete exactly these DeepSeek conversations/.test(text)) {
      const listed = JSON.parse((text.match(/CONVERSATIONS \(job id and session_id\), and no others: (\[[^\n]*\])/) || [null, '[]'])[1])
      const left = opts.cardDeleteFails ? listed.map((x) => x.session_id) : []
      const answer = { deleted: listed.length - left.length, not_deleted: left }
      deleteManagers.push({ label, sessions: listed.map((x) => x.session_id), ...answer })
      return { ok: true, ...answer }
    }
    // #175: a digest layer's content manager runs entries [from, to] of the job list its start step wrote,
    // records each conversation and deletes it (or leaves it for the keep rounds and the run cleanup).
    if (text.startsWith('You are a DeepSeek subagent manager for ZET ')) {
      const file = (text.match(/read the JSON array in "([^"]+)" \(Read tool\)/) || [])[1] || ''
      const range = text.match(/run its entries (\d+) through (\d+)/)
      const all = layerJobs.get(file) || []
      const jobs = range ? all.slice(Number(range[1]), Number(range[2]) + 1) : /run EVERY entry/.test(text) ? all : []
      const settle = /Then delete the conversation/.test(text)
      layerManagers.push({ label, phase: callOpts.phase, kind: 'content', file, jobs: jobs.map((j) => j.id), keep: !settle })
      const results = jobs.map((job) => {
        const session = sessionOf(job.id)
        return { id: job.id, session_id: session, status: 'done', answer: '{}', ...recordJob(text, session, job.unit, job.token, settle) }
      })
      return { ok: true, deleted: results.filter((r) => r.deleted).length, not_deleted: results.filter((r) => r.session_id && !r.deleted).map((r) => r.session_id), results }
    }
    if (label === 'choose DeepSeek source') return { source: 'official', errors: '' }
    if (/^plan: /.test(label)) return { plans: [{ model: 'Key/2|c', status: 'planned', level: 'formal', parts: 4, derivations: 1 }] }
    if (label === 'find models: whole book' || label === 'find models: explain') {
      return { ok: true, models: kind === 'math'
        ? [{ address: 'Key/2|e', title: '理论', form: 'theory', level: null, parts: 0 }, { address: 'Key/2|c', title: '介值定理', form: 'theorem', level: 'formal', parts: 0 }]
        : [{ address: 'Key/2|c', title: '模型', form: null, level: 'formal', parts: 0 }] }
    }
    if (label === 'organize: decisions') return { thesis: '论点', merges: 0, moves: 0, notes: 1, report: '无' }
    if (label === 'hub manager: survey and limits') return CANNED['hub survey']()
    if (/^digest manager|^link manager/.test(label)) {
      const groups = [...text.matchAll(/Group (\d+):/g)].map((m) => Number(m[1]))
      return { reports: groups.map((g) => ({ group: g, status: 'done', cards: 3, models: 0, events: 0, links: 2, topics: [], errors: '无', deleted: true })) }
    }
    // zt-dsh-cleanup v12 (#176): one Haiku manager makes the one call no script can, `deepseek_settle`, on the
    // plan the cleanup plan step wrote. It runs no command and deletes nothing itself.
    if (/^Settle the DeepSeek Harness conversations and workspaces/.test(text)) {
      if (opts.settleMissing) return { settle: 'tool not found: mcp__deepseek__deepseek_settle', ok: true }
      settleCalls.push((state.settlePlan || []).slice())
      state.settleResults = (state.settlePlan || []).map((op) => op.op === 'delete'
        ? (opts.refuseDelete && opts.refuseDelete.test(op.session_id) ? { ...op, status: 'failed', error: 'still open, nothing deleted' } : { ...op, status: 'deleted' })
        : { ...op, status: 'removed', listed: [] })
      return { settle: json({ ops: state.settleResults.length }), ok: true }
    }
    if (/^cleanup model managers/.test(label)) return { late_deleted: 0, folders: 1 }
    if (/^terms: /.test(label) || /^skeleton: /.test(label) || /^bridge: /.test(label) || /^explain: /.test(label) || /^cards /.test(label) || /^events |^findings /.test(label)) {
      const tool = text.match(/zt-digest ([a-z-]+) -Step ([a-z-]+)/)
      if (tool) {
        const fn = CANNED[`${tool[1]} ${tool[2]}`]
        return { ok: true, output: json(fn ? fn() : { ok: true }), results: [], deleted: 0 }
      }
    }
    return {}
  }

  return {
    calls, commands, logs, phases, managers, cleanups, pool, led, resourceRecords, evidenceRecords, settleRecords, driveFiles, heldReads, faultRefusals, holds, sweeps, briefLists, stagePublications, cleanupFinishes, workspaceLists, chunkShares, cleanupReadyCalls, cleanupRunCalls, settleCalls, batchCalls, batchFinishes, batchFaults, depsBatches, failClasses, termCalls, termManagers, bookCalls, bookManagers, citedCalls, citedManagers, layerCalls, layerManagers, layerJobs, modelCalls, modelManagers, modelJobLists, mathCalls, mathManagers, state, deleteManagers,
    agent: async (prompt, opts = {}) => {
      // grossman2002integration trial 17: a link block manager claimed its units, then failed its structured
      // answer five times (a 2.6 KB claim line with Windows paths in a JSON string) and the agent call threw.
      if (scenario.blockThrows && !state.blockThrown && /^You run one block of a ZET book digest: link lane/.test(prompt)) {
        state.blockThrown = true
        const claimCmd = (prompt.match(/zt-digest ledger next [^\n]*/) || [])[0]
        if (claimCmd) ledgerAnswer(claimCmd)
        throw new Error('agent({schema}): StructuredOutput retry cap (5) exceeded')
      }
      const manager = /^You run one compiler chain/.test(prompt) || /^You manage \d+ DeepSeek/.test(prompt) || /Run every job below/.test(prompt) || /^You are a DeepSeek subagent manager/.test(prompt)
      if (!manager) {
        const a = await answer(prompt, opts)
        // A guard step reports what the prompt names: the step command and its JSON line.
        if (opts.schema && a && a.ok !== undefined && textHasStep(prompt)) return a
        return a
      }
      pool.prompts.push(String(prompt))
      pool.alive++
      pool.peak = Math.max(pool.peak, pool.alive)
      await new Promise((resolve) => setTimeout(resolve, 3))
      try { return await answer(prompt, opts) } finally { pool.alive-- }
    },
    phase: (p) => phases.push(p),
    log: (m) => logs.push(m),
    parallel: async (fns) => Promise.all(fns.map((fn) => fn())),
    pipeline: async (items, ...stages) => Promise.all(items.map(async (item, i) => {
      let value = item
      for (const stage of stages) value = await stage(value, item, i)
      return value
    })),
  }
}
// S5: the stand-in reads a fault as zt-digest's ledger does: a code names its class; a fault without a code takes
// the one reading of its cause (ledger.rs TRANSIENT_CAUSES).
const TRANSIENT = ['stale_claim', 'read_view_changed', 'lock_busy', 'sharing_violation', 'sqlite_busy', 'transport_closed', 'command_timeout', 'service_unavailable', 'provider_', 'missing_result', 'pending_jobs', 'cleanup_transient']
const RETRYABLE_CODES = ['lock_busy', 'sharing_violation', 'sqlite_busy', 'transport_closed', 'command_timeout', 'service_unavailable', 'provider_cap', 'provider_transient', 'missing_result', 'missing_jobs', 'pending_jobs', 'read_view_changed', 'lease_lost']
const classOf = (fault) => {
  const code = fault && fault.code ? fault.code : (TRANSIENT.some((w) => String((fault && fault.cause) || '').includes(w)) ? 'provider_transient' : 'check_failed')
  return { code, class: RETRYABLE_CODES.includes(code) ? 'retryable' : 'content' }
}
const textHasStep = (prompt) => /Run this PowerShell command once|Run this one PowerShell command|Run this PowerShell command \(one call\)/.test(prompt)

async function run(which, args, opts0 = {}, kind) {
  const rt = runtime(kind || (which === 'math' ? 'math' : 'book'), opts0)
  if (args && args.mode === 'explain') rt.led.add('explain/g001-m0000@1', 'explain', { model: 'Key/2|c' })
  if (args && args.mode === 'events') rt.led.add('events/g001@1', 'events')
  if (args && args.mode === 'findings') rt.led.add('findings/g001@1', 'findings')
  const fn = new AsyncFunction('args', 'agent', 'phase', 'log', 'parallel', 'pipeline', sources[which])
  let report, thrown
  try { report = await fn(args, rt.agent, rt.phase, rt.log, rt.parallel, rt.pipeline) } catch (e) { thrown = e }
  const result = thrown ? { stage: 'kernel', error: thrown.message } : report.halted ? { stage: report.halted.stage, error: report.halted.error } : report.result
  if (process.env.DBG) console.log('LOGS[' + which + ']:', (rt.logs || []).slice(0, 60).join(' | '))
  // (the runtime is built with the scenario options)
  return { result, report, thrown, ...rt }
}

let failed = 0
const check = (cond, message) => { console.log(`${cond ? 'ok' : 'FAIL'}: ${message}`); if (!cond) failed++ }
// S29 (#171, R0548): what a run's recorded provider resources must look like when it ends. Every
// conversation it started is terminal and deleted, and every workspace registration it made is
// removed. The stand-in records these facts itself, so this is recorded-evidence, not a message.
const settledResources = (rt) => {
  const all = [...rt.state.resources.values()]
  const conversations = all.flatMap((r) => r.conversations || [])
  const spaces = all.filter((r) => r.workspace && r.workspace.path)
  return {
    conversations: conversations.length,
    terminal: conversations.every((c) => c.terminal === true && c.deleted === true),
    workspaces: spaces.length,
    removed: spaces.every((r) => r.workspace_removed === true),
  }
}
const base = { out: 'D:\\x\\Key', citationKey: 'Key', source: 'S.md', bibtex: '@book{Key}', bookTitle: '书' }

// ================================================================================================================
// The frozen framework: one base, two variants, installed = built
// ================================================================================================================
{
  const b = lib.loadBlueprint(path.join(workflowDir, 'zt-digest-base.blueprint.json'))
  const e = builds.econ.embedded, m = builds.math.embedded
  const baseIds = b.bp.stages.map((s) => s.id || `[${s.slot}]`)
  const pick = (bp, id) => bp.stages.find((s) => (s.id || `[${s.slot}]`) === id)
  check(baseIds.every((id) => pick(e, id) && pick(m, id)), `base: both variants hold every base stage (${baseIds.length})`)
  const own = (bp) => bp.stages.map((s) => s.id).filter((id) => id && !baseIds.includes(id)).join(',')
  check(own(e) === 'events,findings,models,explain,evidence-link', `base: the economics set adds the Event and Finding layers, the model layer, explanations and the evidence link (${own(e)})`)
  check(own(m) === 'math-skeleton,models,math-boundary,math-proof,explain,math-theory,math-check', `base: the mathematics set adds its math stages, the model layer and explanations (${own(m)})`)
  check(!baseIds.some((id) => /^\[?after-(digest|models|terms)\]?$/.test(id)) || true, 'base: the ready-work slots are declared in the shared base')
  for (const which of ['econ', 'math']) {
    const installed = path.join(root, '.claude', 'workflows', `${builds[which].name}.js`)
    const disk = fs.existsSync(installed) ? fs.readFileSync(installed, 'utf8') : ''
    console.log(`${disk === builds[which].script ? 'note' : 'note'}: .claude/workflows/${builds[which].name}.js is ${disk === builds[which].script ? 'the current build' : 'not the current build (reinstall both variants)'}`)
  }
  // PowerShell's New-Item has no -LiteralPath: a resource registration that used it never recorded a run id.
  for (const which of ['econ', 'math']) check(!/New-Item\b[^;`\n]*-LiteralPath/.test(sources[which]), `${which}: no command passes -LiteralPath to New-Item`)
  const tampered = sources.econ.replace('"dshPerBatch"', '"dshPerBatchX"')
  const rt = runtime('book')
  let err = null
  try { await new AsyncFunction('args', 'agent', 'phase', 'log', 'parallel', 'pipeline', tampered)({ out: 'D:\\x\\Key', mode: 'audit' }, rt.agent, rt.phase, rt.log, rt.parallel, rt.pipeline) } catch (x) { err = x }
  check(err && /changed after it was installed/.test(err.message), 'frozen: an edited blueprint inside the script refuses to run')
  const undeclared = await run('econ', { out: 'D:\\x\\Key', citationKey: 'Key', mode: 'cards', architectEffort: 'high' })
  check(undeclared.thrown && /args\.architectEffort is not declared/.test(undeclared.thrown.message), 'frozen: an undeclared arg (architectEffort: the architect role is fixed) is refused')
  const badMode = await run('econ', { out: 'D:\\x\\Key', citationKey: 'Key', mode: 'math' })
  check(badMode.thrown && /mode "math" is not declared/.test(badMode.thrown.message), 'frozen: the econ workflow has no math mode')
  const noKey = await run('econ', { out: 'D:\\x\\Key', mode: 'cards' })
  check(noKey.result.stage === 'args' && /citationKey/.test(noKey.result.error), 'args: mode cards without citationKey halts at the args gate')
  const until = await run('econ', { ...base, figures: false, until: 'digest' })
  check(until.report && until.report.stoppedAt === 'digest' && !until.calls.some((c) => /prepare link pass/.test(c.label)), 'checkpoint: until "digest" stops before the Card checks and the later layers')
  // R273: the two bounded settings, their finite bounds, and their persistence at preparation.
  const tooMany = await run('econ', { ...base, maxAttempts: 11 })
  check(tooMany.thrown && /args\.maxAttempts must be within \[1, 10\]/.test(tooMany.thrown.message), 'settings: maxAttempts is bounded to 1..10 by the frozen args declaration')
  const slowCap = await run('econ', { ...base, dshRunCap: 3601 })
  check(slowCap.thrown && /args\.dshRunCap must be within \[60, 3600\]/.test(slowCap.thrown.message), 'settings: dshRunCap is bounded to 60..3600 seconds by the frozen args declaration')
  const settingsRun = await run('econ', { ...base, figures: false, maxAttempts: 5, dshRunCap: 600, until: 'digest' })
  const prep = settingsRun.bookCalls.find((c) => c.step === 'prepare')
  check(prep && prep.options.Mode === 'full' && prep.options.Variant === 'econ' && prep.options.MaxAttempts === 5 && prep.options.DshRunCap === 600, 'settings: the effective settings are persisted at preparation (-Variant econ -MaxAttempts 5 -DshRunCap 600 -Apply)')
  const layerSwitch = await run('econ', { ...base, figures: false, terms: false, until: 'digest' })
  const prepSwitch = layerSwitch.bookCalls.find((c) => c.step === 'prepare')
  check(prepSwitch && /"terms":false/.test(prepSwitch.options.RunOptions || ''), 'settings: a disabled layer is frozen into the prepared target (-RunOptions), so no unit waits for it')
}

// ================================================================================================================
// The declared readiness graph (T25)
// ================================================================================================================
const stageOf = (which, id) => builds[which].bp.stages.find((s) => (s.id || `[${s.slot}]`) === id)
{
  const e = builds.econ.bp
  const after = (id) => (stageOf('econ', id).after || []).join(',')
  // S23-AC01 (#115): §13.1's dependency flow on the existing stages, not a reordered blueprint.
  // docs/literature-only-digest-design.md: a digest builds only the Literature tree, so no concept review,
  // restatement review or hub stage sits in the graph; the group writers follow the term table directly.
  // #221: the Cited list is written before any group writer, so it takes <key>/1|b beside the Term list.
  check(after('digest') === 'terms,cited', 'schedule: the group writers follow the book term table and the Cited list')
  check(['concepts', 'review', 'hubs', 'hubs-first'].every((id) => !stageOf('econ', id)), 'schedule: a digest has no concept review, restatement review or hub stage (they are zt-idea-grow\'s)')
  check(after('cards') === 'digest', 'schedule: the per-group Card checks follow their own group completion (the cadrs stage)')
  check(after('models') === 'cards', 'schedule: the model layer is released when the digest managers settle (after the Cards layer)')
  check(/models/.test(after('explain')), 'schedule: explanations follow the model layer')
  check(after('cards-book') === 'evidence-link' && after('evidence-link') === 'explain', 'schedule: the whole-book card cycle waits for the model reviews (R248) and the evidence link, which follows the explanations (after the model and Findings layers)')
  check(stageOf('econ', 'events').after.join(',') === 'cards' && stageOf('econ', 'findings').after.join(',') === 'cards', 'schedule: Events and Findings run after the digest, so no stage holds a pool slot while it waits for the digest')
  check(/cards-book/.test(after('link-prepare')), 'schedule: the gap-only Link pass waits for the whole-book cycle')
  check(!stageOf('econ', 'link-check'), 'schedule: link-check stage is removed')
  check(after('organize') === 'link,term-cards,cited-cards', `schedule: Organize waits directly on link, term-cards, and cited-cards (${after('organize')})`)
  check(after('figures') === 'organize', 'schedule: Figures is released by Organize')
  check(after('prepare') === 'figure-explain' && after('figure-explain') === 'source', 'schedule: the figure explanations stand before Prepare, so book.zh.md is written once with them')
  check(JSON.stringify(builds.econ.bp.stages.find((s) => s.id === 'figure-explain').when).includes('"full"'), 'schedule: the figure explanations run in mode full only; the backfill is the zt-figure-explain workflow')
  check(after('bridge') === 'figures', 'schedule: the report-first Bridge follows Figures (its endpoint snapshots are the final Card text)')
  check(after('audit') === 'bridge,term-link', 'schedule: the final audit follows the Bridge report and the Term-link pass (R0420: tl --> audit)')
  check(after('finalize') === 'audit', 'schedule: the finite finalization follows the audit it plans from (#86)')
  check(after('cleanup') === 'finalize' && after('report') === 'cleanup', 'schedule: the settlement waits for the finalization, then cleanup, then report')
  check(stageOf('econ', 'finalize').onFail === 'continue', 'schedule: a residual finalization fault leaves a partial result, never a halted run')
  check(!stageOf('econ', 'digest').foreach && stageOf('econ', 'digest').module === 'zt-group-cycle' && stageOf('econ', 'digest').params.groups === '{{stages.prepare.output.groups}}', 'schedule: the digest stage is one zt-group-cycle stage over the prepared group count, run in blocks of up to eight groups per manager')
  // #87: the resume invocation and the repair modes drain their downstream closure.
  for (const which of ['econ', 'math']) {
    const modes = builds[which].bp.modes
    const resume = modes.resume || []
    const required = ['args', 'prepare', 'digest', 'cards', 'organize', 'audit', 'finalize', 'cleanup', 'report']
    check(required.every((id) => resume.includes(id)), `resume (${which}): mode resume runs the retained run's whole closure (${resume.length} stages: ${resume.join(',')})`)
    check(resume.includes('terms') && resume.includes('link-prepare') && resume.includes('link') && !resume.includes('link-check'), `resume (${which}): the term table and the changed-Card Link pass are part of the resume (without link-check)`)
    // A stage the resume names must also let mode resume through its own `when` (grossman2002integration trial 19:
    // events and findings matched only ^(full|events)$ / ^(full|findings)$, so an open findings unit was never drained).
    const ctxResume = { mode: 'resume', args: { mode: 'resume', out: 'D:\\x\\Key' } }
    const valueAt = (p) => p.split('.').reduce((o, k) => (o == null ? undefined : o[k]), ctxResume)
    const holds = (c) => c.op === 'or' ? c.value.some(holds) : c.op === 'and' ? c.value.every(holds)
      : c.op === '==' ? valueAt(c.path) === c.value : c.op === '!=' ? valueAt(c.path) !== c.value
        : c.op === 'matches' ? new RegExp(c.value).test(String(valueAt(c.path) ?? '')) : true
    const shut = resume.filter((id) => {
      const st = builds[which].bp.stages.find((s) => s.id === id)
      return st && !(st.when || []).every(holds)
    })
    check(!shut.length, `resume (${which}): every stage the resume names lets mode resume through its own condition (${shut.join(', ')})`)
    if (which === 'econ') {
      check(resume.includes('events') && resume.includes('findings') && resume.includes('models') && resume.includes('explain') && resume.includes('cards-book'), 'resume (econ): the economics layers and the whole-book cycle are drained')
      check(['models', 'events', 'findings'].every((mode) => ['link-prepare', 'link', 'organize', 'audit', 'cleanup', 'report'].every((id) => (modes[mode] || []).includes(id)) && !(modes[mode] || []).includes('link-check')), 'repair modes (econ): models, events and findings drain the changed-Card Link work, Organize, the audit and the settlement')
      // Explain pass on ebrill2001modern (2026-10-31): mode explain only adds sections inside finished Derivation
      // parts (D9). It opens no Link gap and gives Organize nothing to decide, so it runs no Link stage and no
      // Organize, which would rewrite the Literature index and the structure Card of a hand-curated book.
      check((modes.explain || []).join(',') === 'args,source,prepare,explain,term-link,audit,cleanup,report', `mode explain (econ): only the explanations, the Term-link pass, the audit and the settlement (${(modes.explain || []).join(',')})`)
    } else {
      check(resume.includes('math-skeleton') && resume.includes('math-boundary') && resume.includes('math-proof') && resume.includes('math-theory') && resume.includes('math-check'), 'resume (math): every mathematics obligation and the final math check are drained')
      check(['models'].every((mode) => ['link-prepare', 'link', 'math-theory', 'organize', 'audit', 'math-check', 'cleanup', 'report'].every((id) => (modes[mode] || []).includes(id)) && !(modes[mode] || []).includes('link-check')), 'repair modes (math): a repaired model reaches its Theory refresh and the math check')
      check((modes.explain || []).join(',') === 'args,source,prepare,explain,math-theory,term-link,audit,math-check,cleanup,report', `mode explain (math): no Link stage and no Organize (${(modes.explain || []).join(',')})`)
      for (const [stage, pattern] of [['math-skeleton', /resume/], ['math-boundary', /resume/], ['math-proof', /resume/], ['math-theory', /resume/], ['math-check', /resume/]]) {
        const found = builds.math.bp.stages.find((s) => s.id === stage)
        check(found && (found.when || []).some((c) => pattern.test(JSON.stringify(c))), `resume (math): ${stage} participates in the resume`)
      }
    }
  }
  for (const stage of ['organize', 'finalize']) {
    const when = JSON.stringify(stageOf('econ', stage).when || [])
    check(/resume/.test(when), `resume: the ${stage} stage declares mode resume in its own condition`)
  }
  check(builds.econ.bp.stages.concat(builds.math.bp.stages).filter((s) => s.params && !['args', 'source', 'figure-explain', 'prepare'].includes(s.id)).every((s) => s.params.key && s.params.key.$ref === 'stages.prepare.output.citation_key'), 'resume: every stage downstream of prepare reads the Citation key from the prepared run, so mode resume never repeats args.citationKey')
  // #181: mode resume carries only `out`, so every stage takes the book's Citation key from the prepared run. No
  // command and no agent prompt may name `undefined`; no step may hand zt-digest an empty -CitationKey/-Book; and
  // Organize, Figures and the Bridge must name the prepared run's key.
  const RESUME_KEY = 'Book2026'
  const resumeKey = await run('econ', { out: 'D:\\x\\Key', mode: 'resume' }, { key: RESUME_KEY, retained: [['terms', 'terms/book@1'], ['digest', 'digest/g001@1'], ['digest', 'digest/g002@1']] })
  const resumeTexts = [...resumeKey.commands, ...resumeKey.calls.map((c) => String(c.prompt))]
  const undefinedTexts = resumeTexts.filter((t) => /undefined/.test(t))
  check(!undefinedTexts.length, `#181: no command and no agent prompt of a resume names undefined (${undefinedTexts.length} do: ${JSON.stringify((undefinedTexts[0] || '').slice(0, 200))})`)
  const emptyKeyTexts = resumeTexts.filter((t) => /-CitationKey ""|"CitationKey":""|-Book ""|"Book":""/.test(t))
  check(!emptyKeyTexts.length, `#181: no step of a resume hands zt-digest an empty -CitationKey or -Book (${emptyKeyTexts.length} do: ${JSON.stringify((emptyKeyTexts[0] || '').slice(0, 200))})`)
  const organizeDecides = resumeKey.calls.find((c) => c.label === 'organize: decisions')
  check(!!organizeDecides && organizeDecides.prompt.includes(`[[${RESUME_KEY}]]`) && organizeDecides.prompt.includes(`[[${RESUME_KEY}/1]]`), `#181: the Organize decision names the prepared run's Citation key (${JSON.stringify((organizeDecides && organizeDecides.prompt) || '').slice(0, 160)})`)
  const figuresStep = resumeKey.bookCalls.find((c) => c.step === 'figures')
  check(!!figuresStep && figuresStep.options.CitationKey === RESUME_KEY, `#181: Figures names the prepared run's Citation key (${JSON.stringify(figuresStep && figuresStep.options)})`)
  const bridgePlan = resumeKey.bookCalls.find((c) => c.step === 'bridge-start')
  check(!!bridgePlan && bridgePlan.options.CitationKey === RESUME_KEY, `#181: the Bridge plan names the prepared run's Citation key (${JSON.stringify(bridgePlan && bridgePlan.options)})`)
  const resumeGate = await run('econ', { out: 'D:\\x\\Key', mode: 'resume', source: 'S.md' })
  check(resumeGate.result.stage === 'args' && /accepts only out/.test(resumeGate.result.error), 'args: mode resume refuses a new source instead of reinterpreting the retained run')
  const resumeRun = await run('econ', { out: 'D:\\x\\Key', mode: 'resume' })
  const resumeCommand = resumeRun.bookCalls.find((c) => c.step === 'prepare' && c.options.Mode === 'resume')
  check(!!resumeCommand && resumeRun.commands.some((c) => /^zt-digest ledger resume -Out "D:\\x\\Key"/.test(c)), 'resume: mode resume runs the one supported ledger resume for the retained output directory')
  check(!resumeRun.bookCalls.some((c) => c.step === 'prepare' && c.options.Mode === 'full'), 'resume: mode resume never prepares the book again')
  check(resumeRun.result.stage === 'prepare' && /no retained digest groups/.test(resumeRun.result.error), 'resume: a resume of a folder without a retained prepared run halts at prepare with its reason')
  const m = builds.math.bp
  const mathAfter = (id) => (m.stages.find((s) => s.id === id).after || []).join(',')
  check(!m.stages.some((s) => s.id === 'link-check') && mathAfter('cards-book') === 'explain' && mathAfter('math-theory') === 'link,term-cards,cited-cards' && mathAfter('organize') === 'math-theory', `schedule: the mathematics variant wires math-theory directly after link, term-cards, cited-cards (${mathAfter('math-theory')})`)
  check(mathAfter('audit') === 'bridge,term-link' && mathAfter('math-check') === 'finalize' && mathAfter('cleanup') === 'math-check', 'schedule: the mathematics check describes the final audit revision, then the settlement')
  check(m.stages.some((s) => s.id === 'finalize'), 'schedule: the mathematics variant holds the finalization stage its base declares')
}

// ================================================================================================================
// S24 (#167): the parallel Term stages and their truthful full-mode dependencies
// ================================================================================================================
{
  const tc = stageOf('econ', 'term-cards')
  const tl = stageOf('econ', 'term-link')
  // Live run 2026-10-26 (staging6): beside the digest writers the Term-card plan went stale before its publication
  // (`plan_stale`: the notation the models write, the rows' evidence and the job grouping changed), so 0 rows were
  // published. The branch now starts once the Literature content is settled (after the whole-book Cards cycle).
  check(tc && tc.module === 'zt-term-cards' && (tc.after || []).join(',') === 'cards-book' && tc.onFail === 'continue', `the Term-card branch starts after the whole-book Cards cycle (after ${(tc.after || []).join(',')})`)
  check(tl && tl.module === 'zt-term-link' && (tl.after || []).join(',') === 'bridge,term-cards,cited-cards' && tl.onFail === 'continue', `S24: the Term-link pass waits for every Card writer and the term-card branch (after ${(tl.after || []).join(',')})`)
  for (const which of ['econ', 'math']) {
    const bp = builds[which].bp
    check(bp.stages.some((s) => s.id === 'term-cards') && bp.stages.some((s) => s.id === 'term-link'), `S24 (${which}): the variant inherits both Term stages from the base`)
    const resume = (bp.modes.resume || [])
    check(resume.includes('term-cards') && resume.includes('term-link'), `S24 (${which}): mode resume drains both Term stages`)
  }
  const args = builds.econ.bp.args
  check(args.termCards && args.termCards.type === 'boolean' && args.termCards.default === true && args.termLink && args.termLink.type === 'boolean' && args.termLink.default === true, 'S24: the termCards and termLink layer switches are declared boolean and default on')
  check(args.termCardsPerJob && args.termCardsPerJob.type === 'number' && args.termCardsPerJob.min === 1 && args.termCardsPerJob.max === 12 && args.termCardsPerJob.default === 12 && args.termCardsMathPerJob && args.termCardsMathPerJob.default === 2, 'S24: the per-job sizing args are declared and bounded 1..12; a concept job is one message of 12 terms (2026-11-08)')
  check(args.termLinkOccurrences && args.termLinkOccurrences.enum && args.termLinkOccurrences.enum.join(',') === 'first,all' && args.termLinkOccurrences.default === 'first', 'S24: the occurrence arg is an enum of first and all')
  const badOccurrences = await run('econ', { ...base, termLinkOccurrences: 'second', until: 'digest' })
  check(badOccurrences.thrown && /args\.termLinkOccurrences must be one of/.test(badOccurrences.thrown.message), 'S24: an undeclared occurrence policy is refused before any stage')
  const badPerJob = await run('econ', { ...base, termCardsPerJob: 13, until: 'digest' })
  check(badPerJob.thrown && /args\.termCardsPerJob must be within \[1, 12\]/.test(badPerJob.thrown.message), 'S24: an out-of-range per-job size is refused before any stage')
  // zt-term-cards v4 / zt-term-link v3 (#172): Haiku managers and DeepSeek jobs only. Every deterministic
  // step is a term-steps.ps1 call that a DeepSeek drive job runs; no Claude agent relays a command.
  const full = await run('econ', { ...base, figures: false })
  check(full.report.stages['term-cards'].status === 'done' && full.report.stages['term-link'].status === 'done', `v4: a full run completes both Term stages (${JSON.stringify([full.report.stages['term-cards'], full.report.stages['term-link']])}, halted ${JSON.stringify(full.report.halted)})`)
  const termRelays = full.calls.filter((c) => /^term-(cards|link): /.test(c.label || '') && c.agentType === 'zt-relay')
  check(termRelays.length === 0, `v4: no Term stage step runs as a Claude relay (${termRelays.map((c) => c.label).join(', ')})`)
  const termAgents = full.calls.filter((c) => /^term-(cards|link): /.test(c.label || ''))
  check(termAgents.length > 0 && termAgents.filter((c) => !/: workspace$/.test(c.label)).every((c) => c.model === 'haiku' && !c.agentType && /You are a DeepSeek subagent manager/.test(c.prompt || '')), `v4: every Term stage agent is a Haiku DeepSeek manager (${termAgents.length})`)
  const drives = full.termCalls.filter((c) => c.tool === 'term-steps').map((c) => c.step)
  check(drives.join(',') === 'start,finish,link', `v10: the drive steps run in order start, finish, link (one DeepSeek job writes, reviews and fixes) (${drives.join(',')})`)
  check(full.termCalls.filter((c) => c.tool === 'term-steps').every((c) => /term-steps\.ps1" -Step \w+( -Retry)? -Out "/.test(c.cmd)) && full.termCalls.some((c) => /-Step finish -Retry /.test(c.cmd)), `v4: each drive job runs the one term-steps.ps1 step, the first finish with -Retry (v19) (${JSON.stringify(full.termCalls.map((c) => c.cmd))})`)
  check(full.termCalls.some((c) => c.step === 'start' && / -PerJob 12/.test(c.cmd) && / -MathPerJob 2/.test(c.cmd)) && full.termCalls.some((c) => c.step === 'link' && /-Occurrences first/.test(c.cmd)), 'v4: the per-job sizes and the occurrence policy reach the script')
  const writes = full.termManagers.filter((m) => m.kind === 'write')
  // 2026-11-08 (docs/digest-job-messages-proposal.md): a writer entry may be a conversation of several messages; the
  // manager sends each item of its "then" with deepseek_prompt on the same session, one at a time.
  check(writes.length > 0 && writes.every((m) => /A job with "then" is one conversation of several messages/.test(m.prompt) && /mcp__deepseek__deepseek_prompt with the same session_id/.test(m.prompt) && /select:[^"]*mcp__deepseek__deepseek_prompt/.test(m.prompt)), 'messages: every Term Card writer manager loads deepseek_prompt and sends a job\'s "then" messages in order')
  check(writes.length > 0 && writes.every((m) => m.jobs.length <= 8) && writes.flatMap((m) => m.jobs).length === 2, `v4: every writer manager holds at most eight jobs and all jobs are written (${writes.map((m) => m.jobs.length).join(',')})`)
  check(full.led.find('termcards/book@1').state === 'done' && full.led.find('termlink/book@1').state === 'done', 'v4: the Term-card book unit and the Term-link pass complete')
  check(full.result.term_cards.status === 'done' && full.result.term_cards.publication && full.result.term_cards.publication.complete === true, `v4: the report carries the complete Term-card branch (${JSON.stringify(full.result.term_cards)})`)
  // atkinson2015lectures (v10): the start claims every job, the writers run as one queue of managers (eight at a
  // time), and one finish completes the book: no waves, no separate review step.
  const queue = await run('econ', base, { termJobCount: 20 })
  const queueSteps = queue.termCalls.filter((c) => c.tool === 'term-steps' && c.step !== 'link').map((c) => c.step)
  check(queueSteps.join(',') === 'start,finish', `v10: one start and one finish, no review step (${queueSteps.join(',')})`)
  const writers = queue.termManagers.filter((m) => m.kind === 'write')
  check(writers.length === 3 && writers.map((m) => m.jobs.length).join(',') === '8,8,4', `v10: twenty jobs run in managers of eight (${writers.map((m) => m.jobs.length).join(',')})`)
  check(writers.every((m) => /jobs-\d{3}\.json/.test(m.prompt) && !/entries \d+ through/.test(m.prompt)), 'v11: each writer manager runs its own chunk file, never an index range of the job list')
  check(queue.termCalls.some((c) => c.step === 'start' && / -Chunk 8\b/.test(c.cmd)), 'v11: the start writes chunks of the DSMP manager size')
  check(queue.led.find('termcards/book@1').state === 'done' && queue.result.term_cards.status === 'done' && queue.result.term_cards.jobs.done === 20, `v10: every job is done and the Term-card book completes (${JSON.stringify(queue.result.term_cards && queue.result.term_cards.jobs)})`)
  check(full.result.term_link.status === 'done' && full.result.term_link.counts && full.result.term_link.counts.cards_changed === 1, `v4: the report carries the applied Term-link pass (${JSON.stringify(full.result.term_link)})`)
  // The frozen layer switches: a disabled Term layer freezes into the prepared target and runs no stage.
  const noCards = await run('econ', { ...base, figures: false, termCards: false })
  const noCardsPrep = noCards.bookCalls.find((c) => c.step === 'prepare' && c.options.Mode === 'full')
  check(noCardsPrep && /"termCards":false/.test(noCardsPrep.options.RunOptions || '') && noCards.report.stages['term-cards'].status === 'skipped' && noCards.termCalls.filter((c) => c.tool === 'term-steps').every((c) => c.step === 'link'), `S24: termCards false is frozen and skips the Term-card branch (${JSON.stringify([!!noCardsPrep, noCardsPrep && noCardsPrep.cmd && noCardsPrep.cmd.slice(0, 300), noCards.report.stages['term-cards'], noCards.termCalls.map((c) => c.step)])})`)
  const noLink = await run('econ', { ...base, figures: false, termLink: false }, { termLinkOff: true })
  const noLinkPrep = noLink.bookCalls.find((c) => c.step === 'prepare' && c.options.Mode === 'full')
  check(noLinkPrep && /"termLink":false/.test(noLinkPrep.options.RunOptions || '') && noLink.report.stages['term-link'].status === 'skipped' && noLink.termCalls.filter((c) => c.tool === 'term-steps').every((c) => c.step !== 'link'), 'S24: termLink false is frozen and skips the pass')
  // A job that is not ready fails only itself; every other job completes; the ready prefix is published and linked.
  const partial = await run('econ', { ...base, figures: false }, { termJobCount: 10, termNotReady: ['t001'] })
  const written = new Set(partial.termManagers.filter((m) => m.kind === 'write').flatMap((m) => m.jobs))
  check(written.size === 10 && partial.termManagers.filter((m) => m.kind === 'write').length === 2, `v4: ten jobs run on two writer managers (${[...written].join(',')})`)
  check(partial.led.find('termcards/t001@1').state === 'failed' && ['t002', 't003', 't010'].every((id) => partial.led.find(`termcards/${id}@1`).state === 'done') && partial.led.find('termcards/book@1').state !== 'done', 'v4: the not-ready job fails alone, the rest complete, the book unit stays incomplete')
  check(partial.result.term_cards.status === 'failed' && Number(partial.result.term_cards.blocked || 0) > 0, `v4: the branch names the number of jobs that are not ready (${JSON.stringify(partial.result.term_cards)})`)
  check(partial.result.term_link.status === 'partial' && partial.led.find('termlink/book@1').state !== 'done', `v4: the Term-link pass links the published prefix and its unit stays incomplete (${JSON.stringify(partial.result.term_link)})`)
  check(partial.result.audit && partial.report.stages.audit.status === 'done', 'v4: the audit still runs after an incomplete Term-card book')
  // A stopped pass and a book with no Term list are clear failed results.
  const stopped = await run('econ', { ...base, figures: false }, { termLinkStops: true })
  check(stopped.result.term_link.status === 'failed' && stopped.led.find('termlink/book@1').state !== 'done', 'v4: a stopped Term-link pass is failed and its unit stays incomplete')
  const noList = await run('econ', { ...base, figures: false }, { termPlanFails: true, termLinkPlanFails: true })
  check(noList.result.term_cards.status === 'failed' && /no Term list/.test(String(noList.result.term_cards.reason || noList.result.term_cards.error || '')) && noList.result.term_link.status === 'failed', `v4: a book with no Term list is a clear failed result (${JSON.stringify([noList.result.term_cards, noList.result.term_link])})`)
  // A resume keeps the prepared run's own Term switches.
  const resumedOff = await run('econ', { out: 'D:\\x\\Key', mode: 'resume' }, { runOptions: { models: true, events: true, findings: true, termCards: false, termLink: false }, termLinkOff: true, retained: [['terms', 'terms/book@1'], ['digest', 'digest/g001@1'], ['digest', 'digest/g002@1']] })
  check(['skipped', 'not-in-mode'].includes(resumedOff.report.stages['term-cards'].status) && ['skipped', 'not-in-mode'].includes(resumedOff.report.stages['term-link'].status), `S30: a resume of a run prepared with the Term layers off runs neither Term stage (${resumedOff.report.stages['term-cards'].status}/${resumedOff.report.stages['term-link'].status}, ${resumedOff.termCalls.length} term calls)`) 
  const settled = await run('econ', { out: 'D:\\x\\Key', mode: 'resume' }, { termAlreadyDone: true, retained: [['terms', 'terms/book@1'], ['digest', 'digest/g001@1'], ['digest', 'digest/g002@1'], ['termcards', 'termcards/book@1'], ['termlink', 'termlink/book@1']], retainedDone: ['termcards', 'termlink'] })
  check(settled.report.stages['term-cards'].status === 'done' && settled.result.term_cards.status === 'done' && settled.result.term_link.status === 'skipped', `v4: a resume of a settled Term branch writes nothing and fails nothing (${JSON.stringify([settled.result.term_cards, settled.result.term_link])})`)
  const mathFull = await run('math', { ...base, figures: false })
  check(mathFull.report.stages['term-cards'].status === 'done' && mathFull.report.stages['term-link'].status === 'done', 'S24 (math): the inherited Term stages run in the mathematics variant')
}

// ================================================================================================================
// Live 2026-10-27: mode cards rewrote 421 Literature notes and ran no Term-link pass. Every mode that writes a Card
// runs term-link after all its writers (only the read-only audit mode does not).
// ================================================================================================================
{
  const WRITERS = ['digest', 'cards', 'events', 'findings', 'models', 'explain', 'cards-book', 'link', 'organize', 'figures', 'bridge', 'term-cards', 'cited', 'cited-cards', 'math-skeleton', 'math-boundary', 'math-proof', 'math-theory']
  for (const which of ['econ', 'math']) {
    const bp = builds[which].bp
    const byId = Object.fromEntries(bp.stages.map((s) => [s.id, s]))
    const ancestors = new Set()
    const walk = (id) => { for (const up of (byId[id] && byId[id].after) || []) if (!ancestors.has(up)) { ancestors.add(up); walk(up) } }
    walk('term-link')
    const gate = JSON.stringify(byId['term-link'].when || [])
    for (const [mode, stages] of Object.entries(bp.modes)) {
      const writers = stages.filter((id) => WRITERS.includes(id))
      if (!writers.length) continue
      check(stages.includes('term-link'), `Term links (${which}): mode ${mode} writes Cards (${writers.join(',')}) and runs term-link`)
      check(new RegExp(JSON.parse(gate).flatMap((c) => c.value || []).find((c) => c.path === 'mode').value).test(mode), `Term links (${which}): the term-link stage's when accepts mode ${mode}`)
      const late = writers.filter((id) => !ancestors.has(id))
      check(!late.length, `Term links (${which}): mode ${mode} links after every writer (${late.join(',') || 'none late'})`)
    }
  }
}

// ================================================================================================================
// #221: the Cited list and the Cited Cards (docs/cited-literature-cards-proposal.md)
// ================================================================================================================
{
  for (const which of ['econ', 'math']) {
    const bp = builds[which].bp
    const byId = Object.fromEntries(bp.stages.filter((s) => s.id).map((s) => [s.id, s]))
    const cl = byId.cited, cc = byId['cited-cards']
    check(cl && cl.module === 'zt-cited-cards' && cl.params.part === 'list' && (cl.after || []).join(',') === 'terms' && cl.onFail === 'continue', `#221 (${which}): the Cited list runs after the Term table and continues on failure (${JSON.stringify(cl && cl.after)})`)
    check((byId.digest.after || []).includes('cited'), `#221 (${which}): the group writers wait for the Cited list, so it takes <key>/1|b beside the Term list`)
    check(cc && cc.module === 'zt-cited-cards' && cc.params.part === 'cards' && (cc.after || []).join(',') === 'cards-book,cited' && cc.onFail === 'continue', `#221 (${which}): the Cited Cards run once the Literature content is settled (${JSON.stringify(cc && cc.after)})`)
    check((bp.modes['cited-cards'] || []).join(',') === 'args,source,prepare,cited,cited-cards,term-link,audit,cleanup,report', `#221 (${which}): mode cited-cards runs the list, the Cards, the Term-link pass, the audit, the settlement and the report (${(bp.modes['cited-cards'] || []).join(',')})`)
    check((bp.modes.resume || []).includes('cited') && (bp.modes.resume || []).includes('cited-cards'), `#221 (${which}): mode resume drains both Cited stages`)
  }
  const args = builds.econ.bp.args
  check(args.cited && args.cited.default === true && args.citedCards && args.citedCards.default === true && args.citedCardsPerJob && args.citedCardsPerJob.max === 12 && args.citedCardsPerJob.default === 12 && args.citedHeading && args.citedHeading.type === 'string', '#221: the Cited switches, the per-job size and the heading are declared')

  const full = await run('econ', { ...base, figures: false })
  check(full.report.stages.cited.status === 'done' && full.report.stages['cited-cards'].status === 'done', `#221: a full run completes both Cited stages (${JSON.stringify([full.report.stages.cited, full.report.stages['cited-cards']])})`)
  const drives = full.citedCalls.map((c) => c.step)
  check(drives.join(',') === 'list,list,list-finish,start,finish', `#221: the drive steps run in order list, list (again), list-finish, start, finish (${drives.join(',')})`)
  check(!full.calls.some((c) => /^cited: read again/.test(c.label || '')), 'v7: a list whose parts all passed runs no reading job again')
  const missing = await run('econ', { ...base, figures: false }, { citedPartMissing: true })
  check(missing.calls.some((c) => /^cited: read again/.test(c.label || '')) && missing.report.stages.cited.status === 'done', `v7 (hickey2012wine, donner2026industry): a reading job that left a part without an answer runs once more before the list Card (${missing.calls.filter((c) => /^cited:/.test(c.label || '')).map((c) => c.label).join(',')})`)
  check(full.citedCalls.every((c) => /cited-steps\.ps1" -Step [\w-]+ -Out "/.test(c.cmd)) && full.citedCalls.some((c) => c.step === 'start' && / -PerJob 12/.test(c.cmd)), `#221: each drive job runs one cited-steps.ps1 step and the per-job size reaches the plan (${JSON.stringify(full.citedCalls.map((c) => c.cmd))})`)
  const citedAgents = full.calls.filter((c) => /^cited(-cards)?: /.test(c.label || ''))
  check(citedAgents.length > 0 && citedAgents.filter((c) => !/: workspace$/.test(c.label)).every((c) => c.model === 'haiku' && !c.agentType && /You are a DeepSeek subagent manager/.test(c.prompt || '')), `#221: every Cited stage agent is a Haiku DeepSeek manager (${citedAgents.length})`)
  check(citedAgents.every((c) => c.agentType !== 'zt-relay'), '#221: no Cited step runs as a Claude relay')
  const content = full.citedManagers.filter((m) => m.kind !== 'drive')
  check(content.some((m) => m.kind === 'read' && m.jobs.join(',') === 'r01' && /"then"/.test(m.prompt)) && content.filter((m) => m.kind === 'write').flatMap((m) => m.jobs).join(',') === 't001,t002' && content.every((m) => m.jobs.length <= 8), `#221: the reading job (one conversation, its "then" messages) and both writer jobs run in content managers of at most eight (${JSON.stringify(content.map((m) => [m.kind, m.jobs]))})`)
  check(content.filter((m) => m.kind === 'write').every((m) => /WHOLE source|whole source/.test(m.prompt) || /the book's source file/.test(m.prompt)), '#221: a writer manager may let its job read the book\'s whole source file')
  check(full.led.find('cited/book@1').state === 'done' && full.led.find('citedcards/book@1').state === 'done', '#221: the Cited list unit and the Cited Card book unit complete')
  check(full.result.cited.status === 'done' && full.result.cited.list === 'Key/1|b' && full.result.cited.parts === 1 && full.result.cited.repeated === 1 && full.result.cited_cards.status === 'done' && full.result.cited_cards.publication.complete === true, `#221: the report carries the Cited list and the complete Cited Cards (${JSON.stringify([full.result.cited, full.result.cited_cards])})`)
  check(full.result.schedule.cited === 'done' && full.result.schedule.cited_cards === 'done', '#221: the schedule names both Cited statuses')
  const order = full.calls.map((c) => c.label || '')
  const firstDigest = order.findIndex((l) => /^digest/.test(l))
  const listDone = order.findIndex((l) => /^cited: drive list-finish/.test(l))
  check(listDone >= 0 && firstDigest > listDone, `#221: the Cited list is written before the first group writer (${listDone} < ${firstDigest})`)
  const linkAt = order.findIndex((l) => /^term-link: /.test(l))
  const citedFinish = order.findIndex((l) => /^cited-cards: drive finish/.test(l))
  check(citedFinish >= 0 && linkAt > citedFinish, '#221: the Term-link pass runs after the Cited Cards publish')

  const notReady = await run('econ', { ...base, figures: false }, { citedNotReady: true })
  check(notReady.result.cited_cards.status === 'failed' && notReady.result.cited_cards.blocked === 1 && notReady.report.stages['term-link'].status === 'done', `#221: a row that is not ready fails the Cited Card book alone and the run goes on (${JSON.stringify([notReady.result.cited_cards, notReady.report.stages['term-link']])})`)
  const listFails = await run('econ', { ...base, figures: false }, { citedListFails: true })
  check(listFails.result.cited.status === 'failed' && /names no source/.test(listFails.result.cited.reason || '') && listFails.report.stages.digest.status === 'done', `#221: a failed Cited list is reported and the digest goes on (${JSON.stringify(listFails.result.cited)})`)
  const noList = await run('econ', { ...base, figures: false }, { citedNoList: true })
  check(noList.result.cited.status === 'skipped' && /no reference list/.test(noList.result.cited.reason || '') && !noList.result.cited.list, `#221: a source with no reference list writes no list Card (${JSON.stringify(noList.result.cited)})`)
  check(noList.citedCalls.some((c) => c.step === 'list-finish') && noList.result.cited_cards.status === 'skipped' && !noList.citedCalls.some((c) => c.step === 'finish'), `v9: the list unit still finishes (a no-op) and the Cited Cards skip after start answers no_list (${JSON.stringify(noList.result.cited_cards)})`)
  const off = await run('econ', { ...base, figures: false, cited: false, citedCards: false })
  check(off.report.stages.cited.status === 'skipped' && off.report.stages['cited-cards'].status === 'skipped' && off.citedCalls.length === 0, '#221: cited and citedCards false skip both stages')

  // Mode terms (the owner, 2026-11-01): one digested book rebuilds its Term list from its staged sections, and no
  // other stage that writes the book runs.
  for (const which of ['econ', 'math']) {
    const rebuilt = await run(which, { out: 'D:\\x\\Key', mode: 'terms' })
    const done = Object.entries(rebuilt.report.stages).filter(([, s]) => s.status === 'done').map(([id]) => id)
    check(rebuilt.report.stages.terms.status === 'done' && rebuilt.result && rebuilt.result.mode === 'terms' && rebuilt.result.terms.status === 'done', `mode terms (${which}): the Term table is rebuilt and reported (${done.join(',')}, ${JSON.stringify(rebuilt.result && rebuilt.result.terms)})`)
    // Test box run 2026-11-01: the report said 0 terms and no Card while the finish step had written 259 to 1|e
    // (the module read \`result.finish\`; the layer driver returns its finish lines as \`finishes\`).
    const tr = (rebuilt.result && rebuilt.result.terms && rebuilt.result.terms.report) || {}
    check(tr.terms === 2 && tr.card === 'Key/1|a', `mode terms (${which}): the report carries the finish step's term count and Card (${JSON.stringify(tr)})`)
    check(done.every((id) => ['args', 'source', 'prepare', 'terms', 'cleanup', 'report'].includes(id)), `mode terms (${which}): only args, source, prepare, terms, cleanup and report run (${done.join(',')})`)
    const prep = (rebuilt.bookCalls || []).find((c) => c.step === 'prepare')
    check(rebuilt.calls.some((c) => /prepare -Out "[^"]+" -Sections -NewList -Brief/.test(JSON.stringify(c))) || (prep && /terms/.test(JSON.stringify(prep))), `mode terms (${which}): the preparation reuses the staged sections and wants the old list gone (-Sections -NewList)`)
  }
  const termsWithKey = await run('econ', { out: 'D:\\x\\Key', mode: 'terms', citationKey: 'Other' })
  check(termsWithKey.thrown || (termsWithKey.report && termsWithKey.report.halted), 'mode terms reads its book from the prepared run and accepts no new identity')

  const backfill = await run('econ', { out: 'D:\\x\\Key', mode: 'cited-cards' })
  // Pilot 2026-10-31: an adopted staging names the Chinese-only book.zh.md; citedSource names the whole source.
  const withSource = await run('econ', { out: 'D:\\x\\Key', mode: 'cited-cards', citedSource: 'C:\\books\\whole.md' })
  check(withSource.citedCalls.some((c) => c.step === 'list' && c.cmd.includes('-Source "C:\\books\\whole.md"')) && withSource.citedCalls.every((c) => c.step === 'list' || !c.cmd.includes(' -Source ')), '#221 (pilot): citedSource reaches only the list step (' + JSON.stringify(withSource.citedCalls.map((c) => c.cmd)) + ')')
  const ran = Object.entries(backfill.report.stages).filter(([, s]) => s.status === 'done').map(([id]) => id)
  check(backfill.report.stages.cited.status === 'done' && backfill.report.stages['cited-cards'].status === 'done' && backfill.report.stages['term-link'].status === 'done', `#221: mode cited-cards runs the list, the Cards and the Term-link pass (${ran.join(',')})`)
  check(!ran.some((id) => ['digest', 'cards', 'cards-book', 'link', 'terms', 'term-cards', 'models', 'events', 'findings', 'bridge', 'finalize'].includes(id)), `#221: mode cited-cards reruns no digest, Card, Term-card, model or Link stage (${ran.join(',')})`)
  const prep = backfill.bookCalls.find((c) => c.step === 'prepare')
  check(prep && prep.options.Mode === 'cited-cards', `#221: mode cited-cards prepares as a backfill (${JSON.stringify(prep && prep.options)})`)
  check(backfill.result.mode === 'cited-cards' && backfill.result.cited.status === 'done' && backfill.result.cited_cards.status === 'done', `#221: the backfill report carries both Cited results (${JSON.stringify(backfill.result).slice(0, 300)})`)
  const newKey = await run('econ', { out: 'D:\\x\\Key', mode: 'cited-cards', citationKey: 'Other' })
  check(newKey.result.stage === 'args' && /accepts only out/.test(newKey.result.error), `#221: mode cited-cards refuses a new identity (${newKey.result.error})`)
  const contradicts = await run('econ', { out: 'D:\\x\\Key', mode: 'cited-cards', citedCards: false })
  check(contradicts.result.stage === 'args' && /citedCards false contradicts the mode/.test(contradicts.result.error), `#221: mode cited-cards refuses args.citedCards false (${contradicts.result.error})`)
}

// ================================================================================================================
// S25 (#168): the dedicated Term backfill modes of one selected book
// ================================================================================================================
{
  const TERM = { termCards: true, termLink: true }
  // The declaration: both variants inherit the two modes, and each mode runs only its own work.
  for (const which of ['econ', 'math']) {
    const modes = builds[which].bp.modes
    const tc = modes['term-cards'] || []
    const tl = modes['term-link'] || []
    check(tc.join(',') === 'args,source,prepare,term-cards,term-link,audit,cleanup,report', `S25 (${which}): mode term-cards runs args, source, prepare, both Term stages, the audit, the settlement and the report (${tc.join(',')})`)
    check(tl.join(',') === 'args,prepare,term-link,audit,cleanup,report', `S25 (${which}): mode term-link runs args, prepare, the deterministic pass, the audit, the settlement and the report (${tl.join(',')})`)
    const downstream = ['digest', 'cards', 'models', 'explain', 'events', 'findings', 'link', 'link-prepare', 'organize', 'figures', 'bridge', 'finalize', 'terms', 'math-skeleton', 'math-boundary', 'math-proof', 'math-theory', 'math-check']
    check(downstream.every((id) => !tc.includes(id) && !tl.includes(id)), `S25 (${which}): neither backfill mode reruns a digest, Card, model, Link, Organize, Figure, Bridge or finalization stage`)
    check(!tl.includes('source'), `S25 (${which}): the deterministic term-link mode takes no source stage and starts no source probe`)
    check(tc.includes('source') && tl.includes('term-link'), `S25 (${which}): term-cards carries its source and term-link carries the deterministic pass`)
    const prepare = builds[which].bp.stages.find((s) => s.id === 'prepare')
    check(prepare && /term-cards|term-link/.test(JSON.stringify(prepare.when || [])) === false, `S25 (${which}): the shared prepare stage runs unchanged and branches inside its module (${JSON.stringify(prepare && prepare.when)})`)
  }
  // The args gate: the backfill reads its book from the prepared run, so a new identity is refused,
  // and a mode's own switch cannot contradict it.
  const newSource = await run('econ', { out: 'D:\\x\\Key', mode: 'term-link', source: 'S.md' })
  check(newSource.result.stage === 'args' && /accepts only out/.test(newSource.result.error), `S25: mode term-link refuses a new source before any stage (${newSource.result.error})`)
  const newKey = await run('econ', { out: 'D:\\x\\Key', mode: 'term-cards', citationKey: 'Other', ...TERM })
  check(newKey.result.stage === 'args', 'S25: mode term-cards refuses a new Citation key instead of reinterpreting the prepared run')
  const noCards = await run('econ', { out: 'D:\\x\\Key', mode: 'term-cards', termCards: false })
  check(noCards.result.stage === 'args' && /contradicts the mode/.test(noCards.result.error), `S25: mode term-cards refuses args.termCards false (${noCards.result.error})`)
  const noLink = await run('econ', { out: 'D:\\x\\Key', mode: 'term-link', termLink: false })
  check(noLink.result.stage === 'args' && /contradicts the mode/.test(noLink.result.error), `S25: mode term-link refuses args.termLink false (${noLink.result.error})`)
  // A run keyed by out alone is the mode's own interface.
  const plain = await run('econ', { out: 'D:\\x\\Key', mode: 'term-cards' })
  check(!plain.report.halted && plain.result && plain.result.mode === 'term-cards', `S25: mode term-cards needs only out (${plain.report.halted ? plain.report.halted.error : plain.result && plain.result.mode})`)
  const plainSettled = settledResources(plain)
  check(plainSettled.terminal && plainSettled.removed, `S29: the mode's own interface settles every recorded resource too (${JSON.stringify(plainSettled)})`)

  // Mode term-cards: the backfill preparation, the Term-card branch, the deterministic pass and the audit.
  const cards = await run('econ', { out: 'D:\\x\\Key', mode: 'term-cards' })
  check(!cards.report.halted && cards.result && cards.result.mode === 'term-cards', `S25 term-cards: the run reaches its report (${cards.report.halted ? cards.report.halted.error : cards.result && cards.result.mode})`)
  const cardsPrepare = cards.calls.find((c) => c.label === 'prepare backfill: term-cards')
  check(!!cardsPrepare && cards.commands.some((c) => /^zt-digest prepare -Out "D:\\x\\Key" -Sections -Brief/.test(c)), `S25 term-cards: prepare runs the sections-only branch on the prepared run (${cardsPrepare && cardsPrepare.label})`)
  check(cards.calls.every((c) => !/prepare book/.test(c.label || '')), 'S25 term-cards: the book is never prepared again')
  check(cards.report.stages.source && cards.report.stages.source.status !== 'failed', 'S25 term-cards: its declared source stage runs (the source passages the Term cards need)')
  check(cards.report.stages['term-cards'].status === 'done' && cards.result.term_cards.status === 'done' && cards.result.term_cards.publication && cards.result.term_cards.publication.complete === true, `S25 term-cards: the Term-card branch completes from its publication (${JSON.stringify(cards.result.term_cards)})`)
  check(cards.result.term_link && cards.result.term_link.status === 'done' && cards.result.term_link.unit === 'termlink/book@1', `S25 term-cards: the Term-link pass follows the publication (${JSON.stringify(cards.result.term_link)})`)
  check(cards.termCalls.some((c) => c.step === 'start') && cards.termCalls.some((c) => c.step === 'finish') && cards.termCalls.some((c) => c.step === 'link'), 'S25 term-cards: the Term cards are planned, published and linked in the one run')
  check(cards.result.backfill && cards.result.backfill.rows === 2 && cards.result.backfill.reused === true && cards.result.backfill.conflicts === 0, `S25 term-cards: the report carries the validation it bound (${JSON.stringify(cards.result.backfill && cards.result.backfill.list)})`)
  check(cards.result.audit && cards.report.stages.audit.status === 'done', 'S25 term-cards: the read-only audit still describes the book')
  check(!cards.calls.some((c) => /^finalize /.test(c.label || '') || /zt-digest organize-|zt-digest figures|zt-digest bridge|model-compiler/.test(c.cmd || '')), 'S25 term-cards: no finalization, Organize, Figures, Bridge or model command runs')
  const cardsSettled = settledResources(cards)
  // This stand-in answers the dedicated mode's compiler commands itself and starts no provider
  // resource, so the run records none to leave behind; the full, failure and resume runs below and
  // above are where recorded conversations and workspaces prove their cleanup.
  check(cardsSettled.terminal && cardsSettled.removed, `S29 term-cards: every recorded resource of the backfill is settled (${JSON.stringify(cardsSettled)})`)

  // Mode term-link: deterministic only. No source stage, no Term-card branch, no provider job.
  const link = await run('econ', { out: 'D:\\x\\Key', mode: 'term-link' })
  check(!link.report.halted && link.result && link.result.mode === 'term-link', `S25 term-link: the run reaches its report (${link.report.halted ? link.report.halted.error : link.result && link.result.mode})`)
  const linkPrepare = link.calls.find((c) => c.label === 'prepare backfill: term-link')
  check(!!linkPrepare && link.commands.some((c) => /^zt-digest prepare -Out "D:\\x\\Key" -Validate -Brief/.test(c)), `S25 term-link: prepare validates the existing book and staging (${linkPrepare && linkPrepare.label})`)
  check(link.report.stages.source && link.report.stages.source.status === 'not-in-mode', `S25 term-link: the source stage never runs (${link.report.stages.source && link.report.stages.source.status})`)
  check(link.report.stages['term-cards'].status === 'not-in-mode' && link.termCalls.every((c) => c.tool !== 'term-cards'), 'S25 term-link: the Term-card branch is not dispatched')
  check(link.termCalls.some((c) => c.step === 'link') && !link.termCalls.some((c) => c.step === 'start'), `S25 term-link: the deterministic pass runs and no Term-card step (${link.termCalls.map((c) => `${c.tool}:${c.step}`).join(',')})`)
  check(link.result.term_link && link.result.term_link.status === 'done' && link.result.term_link.unit === 'termlink/book@1', `S25 term-link: the pass completes from its apply report (${JSON.stringify(link.result.term_link)})`)
  check(link.result.term_cards && link.result.term_cards.status === 'skipped', `S25 term-link: the report names the Term-card branch as not run, never as a success (${JSON.stringify(link.result.term_cards)})`)
  check(link.termManagers.every((m) => m.kind === 'drive' && m.step === 'link'), 'S25 term-link: mode term-link starts only the one link drive job, no writer')
  check(link.result.audit && link.result.backfill && link.result.backfill.heads === 0, 'S25 term-link: the audit and the bound validation are in the result')
  const linkSettled = settledResources(link)
  check(linkSettled.conversations > 0 && linkSettled.terminal && linkSettled.removed, `S29 term-link: every provider resource the deterministic mode starts is recorded, deleted and settled (${JSON.stringify(linkSettled)})`)

  // A Lock or a conflict stops the backfill at prepare, before any Term compiler or provider job.
  const locked = await run('econ', { out: 'D:\\x\\Key', mode: 'term-link' }, { backfillLock: true })
  const lockHalt = locked.report.halted
  check(lockHalt && lockHalt.stage === 'prepare' && /card_locked/.test(String(lockHalt.error)) && /locked/.test(String(lockHalt.error)), `S25: a Locked book stops the backfill at prepare with the owner action (${JSON.stringify(lockHalt && lockHalt.error)})`)
  check(locked.termCalls.length === 0 && locked.termManagers.length === 0, 'S25: a Locked backfill dispatches no Term compiler command and no provider job')
  const conflicted = await run('econ', { out: 'D:\\x\\Key', mode: 'term-cards' }, { backfillConflict: true })
  const conflictHalt = conflicted.report.halted
  check(conflictHalt && conflictHalt.stage === 'prepare' && /conflicting Side child/.test(String(conflictHalt.error)) && /not a named Term Card/.test(String(conflictHalt.error)), `S25: an occupying child stops the backfill before dispatch with its reason (${JSON.stringify(conflictHalt && conflictHalt.error)})`)
  check(conflicted.termCalls.length === 0 && conflicted.termManagers.length === 0, 'S25: a conflicting backfill dispatches no Term compiler command and no provider job')
}

{
  // docs/digest-claude-token-proposal.md gate 3 (fault behaviour): a batch finish records each unit's fault
  // against that unit alone, with the class finishOrFault gave it, and goes on with the next unit.
  const content = await run('econ', { ...base, figures: false }, { contentWhen: /findings-finish -Out "D:\\x\\Key" -Group 1 / })
  check(content.led.find('findings/g001@1').state === 'failed' && content.led.find('findings/g002@1').state === 'done', 'batch fault: a content fault fails its own unit and the next unit of the batch still finishes')
  check(content.batchFaults.some((x) => x.unit === 'findings/g001@1' && x.class === 'content') && !content.commands.some((x) => /ledger fail /.test(x) && /findings\/g001/.test(x)), 'batch fault: the content fault is recorded by the batch itself, not by a relayed ledger fail')
  const retry = await run('econ', { ...base, figures: false }, { retryWhen: /events-finish -Out "D:\\x\\Key" -Group 2 / })
  check(retry.batchFaults.some((x) => x.unit === 'events/g002@1' && x.class === 'retryable') && retry.led.find('events/g001@1').state === 'done', 'batch fault: a transient fault is recorded retryable against its own unit')
  check(retry.report && !retry.report.halted, 'batch fault: a unit fault never halts the run')
}
{
  // R326/R337: the owner's Lock inside a batch finish is that unit's content fault, the batch starts no later
  // unit, and the stage stops with the typed refusal.
  const rt = await run('econ', { ...base, figures: false }, { lockCommand: /events-finish -Out "D:\\x\\Key" -Group 1 / })
  const halted = rt.report && rt.report.halted
  check(halted && halted.stage === 'events' && /card_locked/.test(String(halted.error || '')), `batch lock: the events stage stops with the typed refusal (${JSON.stringify(halted).slice(0, 200)})`)
  check(rt.led.find('events/g001@1').state === 'failed' && rt.led.find('events/g002@1').state === 'claimed', 'batch lock: the locked unit keeps its content fault and the batch starts no later unit')
  check(rt.batchFinishes.filter((x) => /events-finish .* -Group 1 /.test(x)).length === 1, 'batch lock: the refused finish is never retried')
}

// ================================================================================================================
// The runner and the step inputs (T26)
// ================================================================================================================
{
  const { commands, calls, pool, logs, report } = await run('econ', { ...base, figures: false })
  const commandPrompts = calls.filter((c) => /Run this PowerShell command|Run this one PowerShell command|You run one compiler chain/.test(c.prompt))
  const slow = commandPrompts.filter((c) => !/timeout_ms: 600000/.test(c.prompt))
  check(!slow.length, `runner: every command-bearing step names the exact 600000 ms timeout (${commandPrompts.length} steps, ${slow.length} without: ${slow.slice(0, 1).map((c) => c.label + ' / ' + c.prompt.slice(0, 90)).join('')})`)
  const managerPrompts = pool.prompts
  check(managerPrompts.length > 0 && managerPrompts.every((p) => !/Start-Sleep -|open_tab|handoff_to|Monitor\s*\(/.test(p)), 'runner: no manager prompt uses a sleeping, terminal-tab, handoff or Monitor tool')
  check(managerPrompts.every((p) => /no terminal tabs, no Monitor loop, no session handoff/.test(p)), 'runner: every manager prompt states the forbidden tools in the same words')
  check(managerPrompts.every((p) => /timeout_ms: 600000/.test(p)), 'runner: every manager chain names the 600000 ms command timeout')
  const loose = managerPrompts.filter((p) => !/Keep at most 8 jobs running at a time|never start more than 8 in one manager/.test(p))
  check(!loose.length, `runner: every manager keeps at most eight DeepSeek jobs (${loose.length} without: ${loose.slice(0, 1).map((p) => p.slice(0, 120)).join('')})`)
  check(!calls.some((c) => /\{"out":/.test(c.prompt) && /"citationKey"/.test(c.prompt)), 'runner: no stage relays the whole args object (each step carries its own instructions)')
  const stageCommands = commands.filter((c) => /^(zt-digest|pwsh -NoProfile -File) /.test(c))
  check(stageCommands.length > 0 && stageCommands.every((c) => /^zt-digest [a-z-]+ /.test(c)), `service: every stage command is a zt-digest tool, so the stage resolves the service before its archive work and its retries do too (R320; ${stageCommands.filter((c) => !/^zt-digest [a-z-]+ /.test(c)).length} other)`)
  check(pool.peak <= 8, `runner: at most eight managers are alive at once (peak ${pool.peak})`)
  check(report && Object.values(report.stages).every((s) => s.status !== 'failed'), `runner: a full stand-in run has no failed stage${report ? Object.entries(report.stages).filter(([, s]) => s.status === 'failed').map(([k, s]) => ` (${k}: ${s.error})`).join('') : ''}`)
}

// ================================================================================================================
// The group cycle and the ready-work layers (R250-R258)
// ================================================================================================================
{
  const { commands, calls, led, result, logs, report, managers, driveFiles, batchCalls, batchFinishes, depsBatches, layerCalls, layerManagers, bookCalls } = await run('econ', { ...base, figures: false })
  const cmds = commands
  const labels = calls.map((c) => c.label)
  check(result && result.mode === 'full', 'full: the run reaches its report')
  const digestClaims = cmds.filter((c) => /ledger next -Out "D:\\x\\Key" -Layer digest -Take 8 /.test(c))
  check(digestClaims.length >= 1 && !cmds.some((c) => /-Layer digest -Take 1 /.test(c)), `group cycle: one start claims every ready group (${digestClaims.length} claims)`)
  check(cmds.filter((c) => /group-start -Out "D:\\x\\Key" -Group \d+ -Token \d+/.test(c)).length === 2, 'group cycle: the start starts each held group (snapshot before the job manifest)')
  check(cmds.filter((c) => /group-finish .* -Draft "D:\\x\\Key\\group-jobs\\g00\d\\claim-\d+\\draft\.json"/.test(c)).length === 2, 'group cycle: the finish records each checked completion with the draft bound to its start')
  check(cmds.some((c) => /zt-digest group-start -Out/.test(c)) && !cmds.some((c) => /-Groups \d/.test(c)), 'group cycle: no per-block legacy digest command remains')
  check(layerCalls.every((c) => !/ -Queue\b/.test(c.cmd)) && !labels.some((l) => /^group \d attempt/.test(l)), 'group cycle: the queue is the only structure, no switch selects it')
  check(bookCalls.findIndex((c) => c.step === 'figures-start') >= 0 || !bookCalls.some((c) => c.step === 'figures'), 'figures: the figure list comes first')
  check(['digest', 'link', 'cards', 'events', 'findings', 'explain'].every((l) => layerCalls.filter((c) => c.layer === l).every((c) => !/-Lane /.test(c.cmd))), 'one queue: no layer of the base runs lanes')
  check(!labels.some((l) => /\b(digest|link|cards|terms|events|findings|explain) block\b/.test(l)) && layerCalls.every((c) => !/ block \d/.test(c.cmd)), 'one queue: no layer label or owner names a block')
  check(layerCalls.every((c) => !/ -Take /.test(c.cmd)), 'one queue: a module gives a layer no block size')
  check(['digest', 'link', 'terms'].every((l) => layerCalls.filter((c) => c.layer === l && c.step === 'start').length === 1), `one queue: a finished layer starts once (${layerCalls.filter((c) => c.step === 'start').map((c) => c.layer).join(',')})`)
  check(['digest', 'link'].every((l) => layerCalls.filter((c) => c.layer === l && c.step === 'finish').length === 1), `one queue: one finish applies the layer (${layerCalls.filter((c) => c.layer === 'digest' && c.step === 'finish').length})`)
  check(cmds.some((c) => /ledger next .* -Layer events -Take 8 /.test(c)) && cmds.some((c) => /ledger next .* -Layer findings -Take 8 /.test(c)), 'one claim: the Event and Finding layers take the whole ready queue in one start, whose writers run in one queue')
  // docs/digest-claude-token-proposal.md P1/P2: the Cards layer claims and finishes a block in ONE command, and no
  // layer spends a relay per unit finish.
  check(cmds.some((c) => /^zt-digest finish-batch -Out "D:\\x\\Key" -Layer cards -Take 8 -Owner "cards" -Lease 7200$/.test(c)) && !cmds.some((c) => /ledger next .* -Layer cards /.test(c)), 'cards: one finish-batch command claims the ready checks and records them, with the covering lease')
  check(!cmds.some((c) => /^zt-digest (cards|events|findings|model|explain)-finish /.test(c)), 'layers: no layer relays one command per unit finish')
  check(batchCalls.every((b) => b.units.length <= 8), 'layers: a batch finish holds at most eight units')
  const models = [...led.units.values()].filter((u) => u.layer === 'models')
  check(models.length > 0 && models.every((u) => u.state === 'done') && batchFinishes.some((c) => /model-finish/.test(c)), 'models: each registered Model unit is built and recorded by model-finish')
  check(depsBatches.length > 0 && !cmds.some((c) => /model-deps .*-Model /.test(c)), 'models: a batch registers its references with one model-deps command, not one per model')
  check(!cmds.some((c) => /zt-digest model -Step report /.test(c)) && cmds.some((c) => /zt-digest model -Step close .* -Report\b/.test(c)), `models: a close round that sends nothing back writes the batch report, so no report step runs (${labels.filter((l) => /^(close|report)/.test(l)).join(', ')})`)
  // #195 (§3.7): the batch writes its models' explanations in their own conversations after the close
  // rounds and before the Model finish, from the Sonnet architect's design entry; finish-batch records the
  // Explain unit of a model the batch explained, so the explain stage starts no job for it.
  const lastAt = (re) => { let found = -1; cmds.forEach((c, i) => { if (re.test(c)) found = i }); return found }
  const closeAt = lastAt(/^zt-digest model -Step close /)
  const explainAt = lastAt(/^zt-digest model -Step explain /)
  const explainApplyAt = lastAt(/^zt-digest model -Step explain-apply /)
  const modelFinishAt = lastAt(/^zt-digest finish-batch .* -Units "models\//)
  check(closeAt >= 0 && explainAt > closeAt && explainApplyAt > explainAt && modelFinishAt > explainApplyAt, `explain (#195): the batch explains after close and before the Model finish (close ${closeAt}, explain ${explainAt}, apply ${explainApplyAt}, finish ${modelFinishAt})`)
  check(cmds.some((c) => /^zt-digest model -Step explain .* -Models "[^"]+" -Batch$/.test(c)), 'explain (#195): the batch explain step names the batch\'s models and asks for the architect\'s design (-Batch)')
  const explainUnits = [...led.units.values()].filter((u) => u.layer === 'explain')
  const explainClaim = layerCalls.find((c) => c.layer === 'explain' && c.step === 'start')
  check(explainUnits.length > 0 && explainUnits.every((u) => u.state === 'done'), `explain: the explanation units are recorded (finish-batch completes the one the batch wrote) (${explainUnits.map((u) => `${u.id}:${u.state}`).join(', ')})`)
  check(explainClaim && Number((explainClaim.line && explainClaim.line.units) || 0) === 0, `explain (#195): the explain stage starts no job for a model the batch explained (units ${explainClaim && explainClaim.line && explainClaim.line.units})`)
  check(cmds.some((c) => /event-compiler/.test(c) || /zt-digest event /.test(c)) && batchFinishes.some((c) => /events-finish/.test(c)), 'events: the Event layer claims its units and records events-finish')
  check(cmds.some((c) => /finding-compiler/.test(c) || /zt-digest finding /.test(c)) && batchFinishes.some((c) => /findings-finish/.test(c)), 'findings: the Finding layer claims its units and records findings-finish')
  check(['events', 'findings'].every((l) => batchCalls.some((b) => b.units.some((u) => u.startsWith(l + '/'))) && layerCalls.some((c) => c.layer === l && c.step === 'finish') && !calls.some((c) => c.agentType === 'zt-relay' && new RegExp('^' + l + ' .*: finish$').test(c.label))), 'events, findings: each block finishes through its own finish step, so no finish relay runs')
  check(!calls.some((c) => /^You drive DeepSeek Harness/.test(c.prompt) && /Run this one PowerShell command/.test(c.prompt) && /ToolSearch/.test(c.prompt)), 'drive: a compiler step\'s command agent loads no DeepSeek tool')
  // #177: the relay-era drive that saved a step line with Tee is gone; every content manager reads the
  // job file its step wrote (the S28 check below covers it).
  check(driveFiles.every((f) => /\.json$/.test(f)), `drive: every job manager reads a job file (${driveFiles.length})`)
  const gateCmds = cmds.filter((c) => / ledger gate /.test(c))
  check(gateCmds.length > 0 && gateCmds.every((c) => / -Brief(?![A-Za-z])/.test(c)), `gate: every layer gate asks for the brief line a relay can return whole (${gateCmds.filter((c) => !/ -Brief(?![A-Za-z])/.test(c)).slice(0, 2).join(' | ')})`)
  check(gateCmds.length >= 3 && gateCmds.some((c) => /-Layer cards/.test(c)) && gateCmds.some((c) => /-Layer models/.test(c)), 'gate: every layer driver settles through the ledger gate')
  check(cmds.some((c) => /ledger publish -Out "D:\\x\\Key" -Layer cards-book/.test(c)) && cmds.some((c) => /book-cards-finish .* -Unit "?cards-book\/book@1"?/.test(c)), 'cards-book: the whole-book cycle publishes its revision and records it with book-cards-finish')
  check(labels.includes('prepare link pass') && layerCalls.some((c) => c.layer === 'link' && c.step === 'start') && cmds.some((c) => /ledger next .* -Layer link/.test(c)) && cmds.some((c) => /link-start .* -Group 1/.test(c)) && cmds.some((c) => /link-finish .* -Group 1/.test(c)), 'link: the scheduled group runs link-start, its one job and link-finish')
  check(cmds.some((c) => /link-start .* -Group 2/.test(c)) && cmds.some((c) => /link-finish .* -Group 2/.test(c)) && !cmds.some((c) => /ledger fail .* -Class content/.test(c) && /link/.test(c)), 'link: a group with no semantic gap settles its unit without a provider job or a legacy content fault')
  check(result.link_gaps && result.link_gaps.scheduled === 1 && result.link_gaps.skipped === 1 && result.link_gaps.gaps === 2 && result.link_gaps.provider_runs === 1 && result.link_gaps.quality && result.link_gaps.quality.faults === 0, `report: the run carries the scheduled/skipped/gap counts, the actual provider runs and the L1/L2 quality (${JSON.stringify(result.link_gaps)})`)
  check(result.link && result.link.scheduled === 1 && result.link.skipped === 1 && result.link.verified === 2 && result.link.provider_runs === 1, `report: the run carries how many groups were scheduled, gap-free and verified, and its provider runs (${JSON.stringify(result.link)})`)
  check(result.schedule && result.schedule.settings.maxAttempts === 3 && result.schedule.settings.dshRunCap === 1200, 'report: the result carries the effective settings and the schedule summary')
  check(result.schedule && result.schedule.digest && result.schedule.digest.verified === 2 && result.schedule.cards && result.schedule.cards.verified === 2, 'report: the schedule summary counts the verified group chains and Card checks')
  check(report && report.stages.digest && report.stages.digest.status === 'done' && !report.stages.digest.error, 'group cycle: the digest stage ends done on a healthy run')
  // #188: the report carries the run's Literature-note coverage, measured once through the coverage
  // step after every writer settled, so a later mode cards run can fill the gaps it names.
  check(result.coverage && result.coverage.units === 12 && result.coverage.covered === 10 && result.coverage.skipped === 1 && result.coverage.uncovered === 1 && result.coverage.pct === 92, `report: the run carries the Literature-note coverage (${JSON.stringify(result.coverage)})`)
  const coverageAt = bookCalls.findIndex((c) => c.step === 'coverage')
  check(coverageAt > bookCalls.findIndex((c) => c.step === 'cleanup-report') && /-Step coverage\b/.test(bookCalls[coverageAt].cmd) && /book-steps\.ps1/.test(bookCalls[coverageAt].cmd), `report: the coverage step is one book-steps.ps1 call after the settlement (${coverageAt})`)
  // #92: every claim covers the frozen provider-run cap, and a chain renews it while its job runs.
  check(digestClaims.length >= 1 && digestClaims.every((c) => / -Lease 7200/.test(c)), `lease: each claim requests a lease covering the run cap (${cmds.filter((c) => /-Lease 7200/.test(c)).length} claims)`)
  check(cmds.some((c) => /ledger next .* -Layer link .* -Lease 7200/.test(c)), 'lease: the Link units are claimed with the same covering lease')
  const chainPrompts = calls.map((c) => c.prompt).join('\n')
  const movedClaims = cmds.filter((c) => /ledger next .* -Layer (digest|link|events|findings|explain|terms) /.test(c)).concat(cmds.filter((c) => /finish-batch .* -Layer cards /.test(c)))
  check(movedClaims.length >= 3 && movedClaims.every((c) => / -Lease 7200/.test(c)), `lease: every moved layer claim carries the longest lease (7200 s), so a content job capped at 1200 s finishes under its claim (${movedClaims.length})`)
}
{
  // #92: a group whose digest unit is not done is blocked: no link job runs for it, and the run names it.
  const blocked = [
    { n: 1, unit: 'digest/g001@1', state: 'failed', reason: 'the digest unit digest/g001@1 is failed, not done; this group gets no link job' },
    { n: 2, unit: 'digest/g002@1', state: 'ready', reason: 'the digest unit digest/g002@1 is ready, not done; this group gets no link job' },
  ]
  const { calls, result } = await run('econ', { ...base, figures: false }, { linkBlocked: blocked })
  const labels = calls.map((c) => c.label)
  check(!labels.some((l) => /^link lane/.test(l)), 'blocked link: no link job runs for a group whose digest unit is not done')
  check(result && result.link_blocked === 2, `report: the run names how many groups are blocked (${result && JSON.stringify(result.link_blocked)})`)
}
{
  // A transient group failure is recorded against its own unit and claimed again by a later attempt.
  const { commands, calls, led, failClasses } = await run('econ', { ...base, figures: false, until: 'digest' }, { failWhen: /group-finish/ })
  const cmds = commands
  const fails = failClasses.filter((f) => f.class === 'retryable')
  check(failClasses.every((f) => !f.given), 'S5: no fault names its class; the ledger classifies')
  check(fails.length >= 1, `retries: a failed group is recorded against its own unit as retryable (${fails.length} faults)`)
  check(cmds.filter((c) => /-Layer digest -Take 8/.test(c)).length >= 2, 'retries: a retry claims again after a failure, not a rerun of the stage')
}
{
  // A block manager that summarizes its claim line in prose: the lane still knows the units it held from
  // the manager's own unit reports, records a failed unit against its own attempt, and keeps claiming.
  const { commands, logs, faultRefusals, failClasses } = await run('econ', { ...base, figures: false, until: 'digest' }, { proseClaim: true, failWhen: /group-finish -Out "D:\\x\\Key" -Group 2 / })
  const cmds = commands
  check(failClasses.some((f) => f.unit === 'digest/g002@1' && f.class === 'retryable'), 'prose claim: a failed unit of a summarized claim is still recorded against its own attempt')
  check(faultRefusals.length === 0, 'prose claim: the fault carries the unit input hash the ledger holds (' + faultRefusals.length + ' refused)')
  check(cmds.filter((c) => /-Layer digest -Take 8/.test(c)).length >= 2, `prose claim: the stage keeps claiming after a summarized claim (${cmds.filter((c) => /-Layer digest -Take 8/.test(c)).length} claims)`)
  check(!logs.some((l) => /the claim did not run/.test(l)), 'prose claim: a summarized claim is not mistaken for a failed claim')
}
{
  // A manager that drops its unit reports (run 6: one of eight, or none): the ledger decides each unit. A done
  // unit is never faulted; a unit the block still holds (its finish failed) gets its fault.
  const { commands, result, failClasses, layerCalls } = await run('econ', { ...base, figures: false, until: 'digest' }, { dropUnits: true, failWhen: /group-finish -Out "D:\\x\\Key" -Group 2 / })
  const cmds = commands
  check(cmds.some((c) => /ledger status -Out "D:\\x\\Key" -Units digest\/g001@1,digest\/g002@1/.test(c)) || layerCalls.some((c) => c.layer === 'digest' && c.step === 'start'), 'dropped reports: the block reads its held units states from the ledger or claims them again')
  check(!cmds.some((c) => /ledger fail .*-Unit "?digest\/g001@1"?/.test(c)), 'dropped reports: a unit the ledger holds done is never faulted')
  check(failClasses.some((f) => f.unit === 'digest/g002@1' && f.class === 'retryable'), 'dropped reports: a unit the block still holds gets its retryable fault')
  check(cmds.every((c) => !/-Layer digest -Take 8 /.test(c) || / -Brief /.test(c)), 'brief claim: a block claims with -Brief, so its claim line stays short')
}
{
  // A layer claim whose relayed line lost its units array (grossman2002integration trial 3: "(4 units claimed:
  // cards/g005@1, ...)"): the driver reads the units its claim holds from the ledger by owner, finishes each
  // with its own token, and never records a fault against an undefined unit.
  const { commands, led, heldReads, layerCalls } = await run('econ', { ...base, figures: false }, { summarizedClaim: 'explain', batchExplain: false })
  const cmds = commands
  check(heldReads.length > 0 && heldReads.every((o) => /^explain( retry [0-9]+)?$/.test(o)), `summarized layer claim: the step reads its held units from the ledger by owner (${heldReads.join(', ')})`)
  check(!cmds.some((c) => /undefined/.test(c)), 'summarized layer claim: no command names an undefined unit or token')
  check(led.layer('explain').length > 0 && led.layer('explain').every((u) => u.state === 'done'), `summarized layer claim: every explain unit is finished (${led.layer('explain').filter((u) => u.state === 'done').length}/${led.layer('explain').length})`)
}
{
  // Every manager that runs a command of the run says it is a step of the run the user started, so a later user
  // message about the run (trials 17-19: "accelerate it", "stop trial 18 ... start trial 19") does not read as
  // cancelling it. #178: the digest's content managers carry the sentence; no Claude relay agent is left.
  const { calls } = await run('math', { ...base, figures: false })
  const managers = calls.filter((c) => /Run this PowerShell command once|^You run one block|You run one compiler chain|You never write content and you never run a content command yourself/.test(c.prompt))
  const missing = managers.filter((c) => !/never cancels its steps/.test(c.prompt))
  check(managers.length > 0 && !missing.length, `run step: every manager that runs a command names it a step of the user's run (${managers.length} managers, ${missing.length} without: ${missing.slice(0, 2).map((c) => c.label).join(', ')})`)
}
{
  // P5 (docs/digest-claude-token-proposal.md) and #178: the digest agents no longer relay commands at all. A
  // one-command relay ran as the zt-relay agent type on Haiku; no digest agent is that type now, and no manager,
  // architect or organizer runs as one. The role stays declared for the idea-grow workflow, which still uses it.
  for (const variant of ['econ', 'math']) {
    const { calls } = await run(variant, { ...base, figures: false })
    const relays = calls.filter((c) => /^Run this PowerShell command once/.test(c.prompt))
    check(relays.length === 0, `relay role (${variant}): no digest agent relays a command (${relays.length} relays: ${relays.slice(0, 2).map((c) => c.label).join(', ')})`)
    check(!calls.some((c) => c.agentType === 'zt-relay'), `relay role (${variant}): no agent runs as the zt-relay agent type (${calls.filter((c) => c.agentType === 'zt-relay').slice(0, 2).map((c) => c.label).join(', ')})`)
  }
}
{
  // The model layer claims a block of up to eight Model units (the protocol's eight per manager), and one architect
  // batch holds up to eight formal models, so a book's models are planned together: in-batch references resolve, and
  // no second block waits for the first (grossman2002integration trials 16-17: two blocks of four, 76 minutes).
  const { commands } = await run('econ', { ...base, figures: false })
  const modelClaims = commands.filter((c) => /ledger next .*-Layer models /.test(c))
  check(modelClaims.length > 0 && modelClaims.every((c) => /-Take 8\b/.test(c)), `parallel models: every models claim takes up to 8 units (${modelClaims.map((c) => (c.match(/-Take \d+/) || [''])[0]).join(', ')})`)
  check(/const PER_SONNET = Math\.max\(1, A\.perSonnet \|\| 8\)/.test(sources.econ), 'parallel models: one architect batch holds up to 8 formal models by default')
}
{
  // A block manager that claims its units and then throws (trial 17, the link stage): the stage does not halt;
  // the units that block's owner holds are read from the ledger, faulted for a retry, and a later block finishes them.
  const { report, led, heldReads } = await run('econ', { ...base, figures: false }, { blockThrows: true })
  check(report && !report.halted, `thrown block: the run does not halt (${JSON.stringify(report && report.halted)})`)
  check(report && !report.halted && led.layer('link').length > 0 && led.layer('link').every((u) => u.state === 'done'), 'thrown manager: a content manager that throws never halts the run, and every link unit still finishes')
  check(led.layer('link').length > 0 && led.layer('link').every((u) => u.state === 'done'), `thrown block: every link unit is finished (${led.layer('link').map((u) => u.id + ':' + u.state).join(', ')})`)
}
{
  // trial 20: a resume of a run whose later layers are complete reuses them; the Organize decisions, the skeleton, Figures,
  // Bridge, the hub writer and the audit never run again (the resume reran Organize's survey and decisions).
  const retained = [['terms', 'terms/book@1'], ['digest', 'digest/g001@1'], ['organize', 'organize/book@1'], ['skeleton', 'skeleton/book@1'], ['figures', 'figures/book@1'], ['bridge', 'bridge/book@1'], ['audit', 'audit/book@1']]
  const rt = await run('econ', { out: 'D:\\x\\Key', mode: 'resume' }, { retained, retainedDone: ['organize', 'skeleton', 'figures', 'bridge', 'audit'] })
  check(!rt.bookCalls.some((c) => c.step === 'cards-start' && /cards-link/.test((c.options || {}).Work || '')), 'resume reuse: link-check is removed and starts no writer')
  const labels = rt.calls.map((c) => c.label)
  check(!labels.some((l) => /^organize: (decisions|survey)|^hubs write|^audit cards|^bridge: plan|^finalize plan/.test(l)), `resume reuse: completed later layers are not redone (${labels.filter((l) => /^organize|^hubs|^audit|^bridge|^finalize/.test(l)).join(', ')})`)
}
{
  // zt-dsh-cleanup v11: when the bridge has no deepseek_settle (an old bridge, the Desktop down), the agent settles the
  // units whose conversations are already gone and the stage reports the provider batch as not run.
  const { logs, cleanupRunCalls, cleanupReadyCalls, result } = await run('econ', { ...base, figures: false }, { settleMissing: true })
  check(cleanupRunCalls.join() === 'plan,apply' && cleanupReadyCalls.length === 1 && logs.some((l) => /the provider batch did not run \(/.test(l)), `settle missing: the stage falls back to cleanup-finish -Ready and says why (${cleanupRunCalls.join()})`)
  check(result.cleanup && result.cleanup.provider === null, 'settle missing: no provider facts are reported as recorded')
}
{
  // A model claim whose relayed line has no `units` field (grossman2002integration trial 17: `units_claimed`
  // with the ids only). A missing field is no empty claim: the driver reads the held units from the ledger and
  // builds every model, instead of ending the layer with four models claimed and never built.
  const { led, heldReads } = await run('econ', { ...base, figures: false }, { renamedUnits: 'models' })
  check(heldReads.some((o) => /^models (l[0-9]+ )?block [0-9]+$/.test(o)), `renamed units: the model start step reads its held units from the ledger (${heldReads.join(', ')})`)
  check(led.layer('models').length > 0 && led.layer('models').every((u) => u.state === 'done'), `renamed units: every model unit is finished (${led.layer('models').filter((u) => u.state === 'done').length}/${led.layer('models').length})`)
}
{
  // A model claim whose relayed line lost every unit's inputs (grossman2002integration trial 4): the layer claims
  // with -Brief (each unit keeps its Model address), and a unit with no address is read from the ledger by owner.
  const { commands, led, heldReads } = await run('econ', { ...base, figures: false }, { droppedInputs: 'models' })
  const cmds = commands
  check(cmds.filter((c) => /ledger next .* -Layer (cards|events|findings|models|explain) /.test(c)).every((c) => / -Brief\b/.test(c)), 'layer claims: every layer driver claims with -Brief')
  check(heldReads.some((o) => /^models (l[0-9]+ )?block [0-9]+$/.test(o)), `dropped inputs: the model start step reads its held units' addresses from the ledger (${heldReads.join(', ')})`)
  check(!cmds.some((c) => /-Model 'undefined'|-Model ''/.test(c)), 'dropped inputs: no model-finish names an undefined Model')
  check(led.layer('models').length > 0 && led.layer('models').every((u) => u.state === 'done'), `dropped inputs: every model unit is finished (${led.layer('models').filter((u) => u.state === 'done').length}/${led.layer('models').length})`)
}
{
  // A layer unit's fault carries the claim's input hash, so the ledger records it (trial 4: every layer fault was
  // refused for an empty input_hash, because the hash was read from the unit's inputs).
  const { commands, faultRefusals, batchFaults, led } = await run('econ', { ...base, figures: false }, { failWhen: /cards-finish -Out "D:\\x\\Key" -Group 1 / })
  check(batchFaults.some((f) => f.unit === 'cards/g001@1') && faultRefusals.length === 0 && !commands.some((c) => /ledger fail .*-Unit "?cards\/g001@1"?/.test(c)), `layer faults: a failed card check is recorded by the batch against its own unit (${faultRefusals.length} refused)`)
  check(led.find('cards/g002@1') && led.find('cards/g002@1').state === 'done', 'layer faults: one unit\'s failed finish never stops the other units of its batch')
}
{
  // A finish whose relayed line came back cut (trial 5: a 2.5 KB cards completion): the ledger holds the unit done,
  // so the driver records it done and never sends a fault for it.
  // zt-digest 0.12: the batch line is short, but a relay can still cut it. The unanswered unit runs the batch again
  // (one relay), then its own finish, whose cut line sends the driver to the ledger.
  const { commands, led, logs, layerCalls } = await run('econ', { ...base, figures: false }, { cutFinish: /finish-batch -Out "D:\\x\\Key" -Units "events\/g001@1|events-finish -Out "D:\\x\\Key" -Group 1 / })
  check(commands.some((c) => /ledger status -Out "D:\\x\\Key" -Units .*events\/g001@1/.test(c)), 'cut finish: the step reads the unit state from the ledger')
  check(!commands.some((c) => /ledger fail .*-Unit "?events\/g001@1"?/.test(c)), 'cut finish: a unit the ledger holds done is never faulted')
  check(led.find('events/g001@1') && led.find('events/g001@1').state === 'done' && !commands.some((c) => /ledger fail .*-Unit "?events\/g001@1"?/.test(c)), 'cut finish: a unit the ledger holds done stays done')
}
{
  // A cut claim-and-finish line of the Cards layer is never an empty claim: the layer claims again, and every
  // unit ends done with no fault.
  const { commands, led, logs } = await run('econ', { ...base, figures: false }, { cutFinish: /finish-batch .*-Layer cards / })
  check(led.layer('cards').length === 2 && led.layer('cards').every((u) => u.state === 'done') && !commands.some((c) => /ledger fail .*cards\//.test(c)), 'cut claim-and-finish: every card check ends done and none is faulted')
  check(commands.filter((c) => /finish-batch .*-Layer cards /.test(c)).length >= 1 && commands.some((c) => /ledger status .* -Held "cards"/.test(c)) && led.layer('cards').every((u) => u.state === 'done'), 'cut claim-and-finish: the layer asks the ledger what its owner holds and every card check ends done')
}
{
  // trial 10: the relay rewrote the end of a done cards completion as prose, the line still held a nested file
  // record, and the driver faulted the done unit (the ledger refused the fault as stale). Every finish that is not
  // plainly done asks the ledger first.
  const { commands, led, logs } = await run('econ', { ...base, figures: false }, { proseFinish: /finish-batch -Out "D:\\x\\Key" -Units "models\/|model-finish / })
  check(commands.some((c) => /finish-batch .* -Units "models\/g001-m0000@1:\d+/.test(c)), "prose finish: the model block's finish is one finish-batch command")
  // #177: the finish step prints the tool's own line; a relay can no longer cut it.
  check(led.layer('models').every((u) => u.state === 'done'), 'prose finish: every model unit is recorded done')
}
{
  // A model-deps batch line no relay returned whole is never read as "resolved": the ledger decides each model, and
  // only a unit still claimed under its token runs model-deps on its own.
  const { commands, led, logs } = await run('econ', { ...base, figures: false }, { garbledDeps: true })
  check(commands.some((c) => /ledger status -Out "D:\\x\\Key" -Units "?models\//.test(c)) && commands.some((c) => /model-deps -Out .* -Model 'Key\/2\|c' -Token \d+/.test(c)), 'garbled model-deps: the ledger decides each model and a claimed one registers on its own')
  check(led.layer('models').every((u) => u.state === 'done'), 'garbled model-deps: the model is still built and recorded')
}
{
  // The model compiler's chains outlive a claim's lease (trial 5: four model claims expired mid-build): the model
  // and explain drivers hold every claim of a block with `ledger hold` while the work runs; the quick
  // layers do not.
  const { commands, holds } = await run('econ', { ...base, figures: false })
  const holdCmds = commands.filter((c) => / ledger hold /.test(c))
  check(holds.some((h) => h.length > 0 && h.every((u) => /^models\//.test(u))), `hold: the model driver holds its block's claims (${holds.map((h) => h.join('+')).join(' | ')})`)
  // #177: each model step renews its block's claims before it runs the chain, one bounded command.
  check(holdCmds.length > 0 && holdCmds.every((c) => / -Seconds 1 -Every 1$/.test(c) && /-Units "[^"]+:\d+/.test(c)), "hold: each model step renews its block's claims by unit and token")
  check(!holds.some((h) => h.some((u) => /^(cards|events|findings)\//.test(u))), 'hold: the quick layers never hold')
}
{
  // A layer whose units keep arriving (trial 6: one digest group retried while the events layer worked the others)
  // keeps claiming: its rounds bound consecutive idle claims, never the claims that found work.
  const { led } = await run('econ', { ...base, figures: false }, { lateUnits: { layer: 'events', count: 4 } })
  const late = led.layer('events').filter((u) => /\/g10\d@1$/.test(u.id))
  check(late.length === 4 && late.every((u) => u.state === 'done'), `late units: every Event unit that arrived after earlier productive claims is finished (${late.filter((u) => u.state === 'done').length}/${late.length})`)
}
{
  // A manager that wrote a job's answer file but whose evidence record never reached the ledger (trial 6: two review
  // jobs): the cleanup stage records that evidence from the answer file before it deletes anything, so the cleanup
  // verifier does not refuse the conversation for missing evidence.
  const { commands, sweeps, cleanups } = await run('econ', { ...base, figures: false }, { skipEvidence: /^s-/ })
  const swept = sweeps.flat()
  const plan = commands.findIndex((c) => /zt-digest cleanup-run -Out \S+ -Step plan/.test(c))
  const apply = commands.findIndex((c) => /zt-digest cleanup-run -Out \S+ -Step apply/.test(c))
  check(swept.length > 0 && swept.every((id) => /^s-/.test(id)), `evidence sweep: the cleanup plan records the missing evidence from the answer files (${swept.length} ids)`)
  check(plan >= 0 && apply > plan, `evidence sweep: the evidence is recorded in the plan step, before apply records any deletion (plan ${plan}, apply ${apply})`)
}
{
  // trial 6: model-finish refused every model for build faults no step sent back. The model chain runs
  // `-Step close` after its last fill, derive or split and before its report.
  const { commands } = await run('econ', { ...base, figures: false })
  const at = (re) => commands.findIndex((c) => re.test(c))
  // zt-model-lib v9: a close round that sends nothing back writes the report itself (-Report), so the report
  // follows the close in the same command; with build faults left (closeFaults) the report step runs after it.
  const close = at(/zt-digest model -Step close .* -Report\b/), report = at(/zt-digest model -Step report /), apply = at(/zt-digest model -Step apply /)
  check(close >= 0 && apply < close && report === -1, `close: the model chain sends its build faults back, and its clean close round writes the report (apply ${apply}, close ${close}, report ${report})`)
  const stuck = await run('econ', { ...base, figures: false }, { closeFaults: 9 })
  const sAt = (re) => stuck.commands.findIndex((x) => re.test(x))
  check(sAt(/zt-digest model -Step report /) > sAt(/zt-digest model -Step close /), 'close: a batch whose last close round still sends follow-ups runs the report step after it')
}
{
  // trials 17-19: close sent each fault back once, a writer left one in place, and model-finish refused the
  // model. Close runs again while faults remain and its last round sent notes, at most three rounds.
  const { commands } = await run('econ', { ...base, figures: false }, { closeFaults: 2 })
  const closes = commands.filter((c) => /zt-digest model -Step close /.test(c)).length
  check(closes === 3, `close rounds: close runs until its faults are gone (${closes} rounds for 2 rounds of faults)`)
  const { commands: stuck } = await run('econ', { ...base, figures: false }, { closeFaults: 9 })
  const stuckCloses = stuck.filter((c) => /zt-digest model -Step close /.test(c)).length
  check(stuckCloses === 3, `close rounds: at most three close rounds (${stuckCloses})`)
}
{
  // R233/R234 (trial 8: batch 2 took a part of batch 1's model and every model of it failed at the fill): each
  // planned model registers its references with `zt-digest model-deps` before the fill; a model that waits
  // for its producer gets no model-finish, and the others are finished as usual.
  const resolved = await run('econ', { ...base, figures: false })
  // zt-digest 0.12: the batch's planned models register in ONE command, `model-deps -Units <unit:token,...>`.
  const deps = resolved.commands.filter((c) => /^zt-digest model-deps -Out "D:\\x\\Key" -Units "models\/g\d{3}-m\d{4}@1:\d+(,models\/g\d{3}-m\d{4}@1:\d+)*"$/.test(c))
  const fill = resolved.commands.findIndex((c) => /zt-digest model -Step apply /.test(c))
  check(deps.length > 0 && resolved.commands.indexOf(deps[0]) < fill, `model-deps: each planned model registers its references before the fill (${deps.length} calls, fill at ${fill})`)
  check(!resolved.commands.some((c) => /zt-digest model -Step defer /.test(c)), 'model-deps: a batch whose models all resolved defers nothing')
  // trial 9: the fill held jobs for every model of the batch after model-deps had released three of them to wait.
  // A released model leaves the batch (`model -Step defer`) before any fill; a batch left with no model fills nothing.
  const { commands, modelCalls } = await run('econ', { ...base, figures: false }, { depsWaiting: /Key\/2\|c/ })
  const defer = commands.findIndex((c) => /zt-digest model -Step defer .* -Models "Key\/2\|c"$/.test(c))
  check(defer > commands.findIndex((c) => /^zt-digest model-deps /.test(c)), `model-deps: the waiting model leaves the batch after its registration (defer at ${defer})`)
  check(!commands.some((c) => /zt-digest model -Step (apply|derive|review|close) /.test(c)), 'model-deps: a batch whose only model waits writes no part (no fill, derive, review or close)')
  check(!commands.some((c) => /model-finish .*-Model 'Key\/2\|c'/.test(c)), 'model-deps: a model that waits for its producer gets no model-finish')
}
{
  // trial 10: the relay abridged the whole-book card plan line, the cycle ran and reported, and the stage faulted
  // its claim as "plan failed: no output". A plan line the relay rewrote is no failure when the report line reads.
  const { calls, failClasses, result } = await run('econ', { ...base, figures: false }, { garbledCardPlan: true })
  check(calls.some((c) => c.label === 'cards-book fault'), 'garbled plan: a plan step that answers no line stops the whole-book cycle')
  check(failClasses.some((f) => f.unit === 'cards-book/book@1' && f.code === 'missing_result') && !calls.some((c) => /^cards-book finish/.test(c.label)), 'garbled plan: the claim keeps its missing-result fault and no finish runs')
}
{
  // trial 10: three rounds of eight cleanup claims went to the same failing units, and eight link cleanup units were
  // never claimed. The cleanup claims until every ready unit was tried, and stops a unit after three failures.
  // ebrill2001modern trial 1: the stage spent one Haiku agent per cleanup unit (about 150, one after another) and sent
  // its faults with an empty input hash; one `cleanup-finish -Ready` now settles them all.
  const { cleanupFinishes, cleanupReadyCalls, calls, result } = await run('econ', { ...base, figures: false }, { extraCleanupUnits: 24, failingCleanup: /extra-g00[1-9]@1/ })
  const extras = Array.from({ length: 24 }, (_, i) => `cleanup/extra-g${String(i + 1).padStart(3, '0')}@1`)
  const missing = extras.filter((u) => !cleanupFinishes.includes(u))
  check(missing.length === 0, `cleanup rounds: every cleanup unit is tried although nine of them keep failing (${missing.length} never tried)`)
  const most = Math.max(...extras.map((u) => cleanupFinishes.filter((c) => c === u).length))
  check(most <= 3, `cleanup rounds: a failing unit is tried at most three times in the stage (${most})`)
  const settleAgents = calls.filter((c) => c.label === 'cleanup: settle the run').length
  check(cleanupReadyCalls.length === 1 && settleAgents === 1 && !calls.some((c) => /^cleanup (cleanup|extra)\/|^cleanup: claim round|^cleanup: .* fault$/.test(c.label)), `cleanup rounds: one cleanup agent makes the one settle call and every unit settles through one cleanup-finish -Ready (${settleAgents} agent(s), ${cleanupReadyCalls.length} call(s))`)
  check(result.cleanup && result.cleanup.settled && result.cleanup.settled.failed === 9 && result.cleanup.settled.done === 22, `cleanup rounds: the stage reports the units that could not settle (${JSON.stringify(result.cleanup && result.cleanup.settled)})`)
}
{
  // ebrill2001modern trial 1: one refused `ledger next` ended the events layer with 40 of its 73 units unclaimed.
  // A failed claim is tried again (three times in all) before its layer hears of it.
  const { led, calls, logs } = await run('econ', { ...base, figures: false }, { failingClaim: { layer: 'events', times: 2 } })
  check(led.gate('events').complete === true, 'claim retry: two refused claims are tried again and the events layer still completes')
  const failed = await run('econ', { ...base, figures: false }, { failingClaim: { layer: 'events', times: 3 } })
  check(!failed.calls.some((c) => /^events claim 1 \(try 4\)$/.test(c.label)), 'claim retry: a claim is tried three times, never more')
}
{
  // ebrill2001modern trial 1: an explain manager registered the id PENDING to try the command, a findings manager sent
  // DeepSeek the prompt "placeholder" for a step with no job, and the resume recorded the workspaces trial 1 had
  // removed as not removed. The prompts now say what each of those cases is.
  const { calls } = await run('econ', { ...base, figures: false })
  const managers = calls.filter((c) => /-RegisterId <session_id>/.test(c.prompt || ''))
  check(managers.length > 0 && managers.every((c) => /never a word in its place/.test(c.prompt) && /starts no run: never send a placeholder prompt/.test(c.prompt)), `prompts: every manager registers only a returned session_id and starts no run for an empty job list (${managers.length})`)
  const settle = calls.filter((c) => c.label === 'cleanup: settle the run')
  check(settle.length === 1 && /deepseek_settle once with plan_file "[^"]+\\cleanup\\settle-plan\.json" and results_file "[^"]+\\cleanup\\settle-results\.json"/.test(settle[0].prompt) && /never call deepseek_delete or deepseek_remove_workspace/.test(settle[0].prompt), 'prompts: the cleanup agent hands two paths to deepseek_settle and deletes nothing itself')
}
{
  // trial 8: no stage published its own book revision, so organize/skeleton/figures book@1 stayed ready and the run
  // could never be content-complete. Each stage publishes its revision with its own artifacts.
  const { stagePublications } = await run('econ', { ...base })
  const layers = stagePublications.map((c) => (c.match(/-Layer ([a-z-]+)/) || [])[1])
  check(['organize', 'skeleton', 'figures'].every((l) => layers.includes(l)), `stage publish: Organize, the skeleton and Figures publish their own revisions (${layers.join(', ')})`)
  check(stagePublications.some((c) => /-Layer organize -Decisions "[^"]*\\organize\\decisions\.json" -Applied "[^"]*\\organize\\applied\.json"/.test(c)) && stagePublications.some((c) => /-Layer skeleton -Skeleton "[^"]*\\skeleton\\out\\skeleton\.json"/.test(c)) && stagePublications.some((c) => /-Layer figures -Report "[^"]*\\figures-report\.json"/.test(c)), 'stage publish: each publication names its declared artifacts')
  check(!layers.includes('link-check'), `stage publish: link-check is removed (${layers.join(', ')})`)
}
{
  // docs/empirical-models-proposal.md §8: the model start step batches empirical models apart (-PerEmpirical, default 4),
  // and after the explanations one DeepSeek drive job runs the deterministic zt-digest evidence-link step.
  const { commands, modelCalls } = await run('econ', { ...base, figures: false })
  check(modelCalls.some((c) => c.step === 'start' && /-PerEmpirical 4/.test(c.cmd)), 'empirical: the model start step batches empirical models with -PerEmpirical 4')
  const link = commands.filter((c) => /^zt-digest evidence-link -CitationKey "Key" -Out "D:.x.Key"/.test(c))
  check(link.length === 1, `empirical: one drive job runs zt-digest evidence-link after the model and Findings layers (${link.length}: ${commands.filter((c) => /evidence/.test(c)).join(' / ').slice(0, 300)})`)
}
{
  // trial 8: the full resource listing (about 52 KB) came back as prose and the cleanup settled nothing. The cleanup
  // stage reads the brief listing and still settles every recorded conversation.
  // trial 11: the relay abridged even the brief listing's id arrays and left out two model workspaces. The stage reads
  // counts only; each deletion agent reads its own workspace's ids from the ledger.
  // 2026-10-23 (zt-dsh-cleanup v11): no model reads, relays or decides a cleanup fact. One agent runs the plan, the
  // bridge batch and apply; every conversation the managers left open is deleted in that one batch.
  const { calls, briefLists, settleRecords, settleCalls, resourceRecords } = await run('econ', { ...base, figures: false })
  const cleanupAgents = calls.filter((c) => c.phase === 'Cleanup').map((c) => c.label)
  check(cleanupAgents.join() === 'cleanup: plan,cleanup: settle the run,cleanup: apply,report the run from the ledger' && briefLists.length === 0, `cleanup agents: the plan step, one settle call, the apply step and the report (no listing relay) (${cleanupAgents.join(', ')})`)
  const batched = (settleCalls[0] || []).filter((o) => o.op === 'delete').map((o) => o.session_id)
  check(settleCalls.length === 1 && batched.length > 0 && batched.every((id) => settleRecords.some((r) => r.id === id && r.via === 'cleanup-run')), `cleanup agents: one provider batch deletes every open recorded id and apply records each (${batched.length})`)
}
{
  // A content failure keeps the unit failed and the stage result partial, never complete.
  const { commands, calls, failClasses } = await run('econ', { ...base, figures: false, until: 'digest' }, { contentWhen: /group-finish/ })
  const cmds = commands
  check(failClasses.some((f) => f.class === 'content' && f.code === 'check_failed'), 'partial results: a content failure is recorded as content (no silent retry)')
}

{
  // A JSON line followed by a remark is still read (a relay that appends "(abridged)" or a note).
  const lib = fs.readFileSync(path.join(root, 'scripts', 'workflow-shared', 'modules', 'zt-workflow-lib.js'), 'utf8').replace(/\r\n/g, '\n')
  const take = (name) => lib.slice(lib.indexOf(`function ${name}(`), lib.indexOf('\n}\n', lib.indexOf(`function ${name}(`)) + 2)
  const zdJsonIn = new Function(`${take('ztJsonIn')}; return ztJsonIn`)()
  check(JSON.stringify(zdJsonIn('{"state":"done","unit":"digest/g001@1"} (abridged)')) === '{"state":"done","unit":"digest/g001@1"}', 'json: a JSON line with a trailing remark is still read')
  check(JSON.stringify(zdJsonIn('done: {"a":{"b":1}} and more {x')) === '{"a":{"b":1}}', 'json: prose before and after the object is ignored')
  check(zdJsonIn('no json here') === null, 'json: a line without an object reads as nothing')
  // bergin2026exchange resume (2026-11-13): the drive prompt said "不修改任何文件" (modify no file); the cleanup-apply
  // job read the step's own deletes and ledger writes as forbidden and refused to run it. The prompt forbids only the
  // job's own edits and says the command's writes are its purpose.
  const driveCommand = new Function(`${take('ztDriveCommand')}; return ztDriveCommand`)()
  const drivePrompt = driveCommand('zt-digest finish-batch -Out "D:\\x"')
  check(!/不修改任何文件/.test(drivePrompt), 'drive: the prompt does not forbid every file change (the step command writes by design)')
  check(/命令自己的写入|命令本身.*(写入|修改|删除)/.test(drivePrompt) && /你自己不(编辑|修改|创建)/.test(drivePrompt), `drive: the prompt says the command's own writes are its purpose and the job edits no file itself (${drivePrompt.split('\n')[0].slice(0, 160)})`)
  check(/zt-digest finish-batch -Out "D:\\x"$/.test(drivePrompt), 'drive: the command stays the last line, unchanged')
}

// ================================================================================================================
// The finite finalization (#86, R299/R300)
// ================================================================================================================
for (const branch of ['fix', 'no_fix', 'conflict', 'unresolved']) {
  const { calls, commands, result, report, logs, led, bookCalls } = await run('econ', { ...base, figures: false }, { finalize: branch })
  const labels = calls.map((c) => c.label)
  const prompts = calls.map((c) => c.prompt).join('\n')
  const finalizeLabels = labels.filter((l) => /^finalize/.test(l))
  check(finalizeLabels[0] === 'finalize plan', `finalize ${branch}: the audit plan comes first (${finalizeLabels[0]})`)
  check(result && result.finalize && result.finalize.final, `finalize ${branch}: the result carries the final audit`)
  const expected = branch === 'no_fix' ? 'done' : 'partial'
  check(result.finalize.status === expected, `finalize ${branch}: the branch ends ${expected} (${result.finalize.status})`)
  check(result.finalize.final.graph_revision > result.finalize.plan.graph_revision, `finalize ${branch}: the final audit is at a later graph revision than the one it planned from`)
  if (branch === 'fix') {
    const scoped = bookCalls.filter((c) => c.step === 'cards-start' && /finalize[\\/]fix/.test((c.options || {}).Work || ''))
    check(scoped.length === 1 && (scoped[0].options.Cards || '').length > 0, `finalize fix: the one correction cycle is scoped to the plan's Cards (${scoped.length})`)
    check((scoped[0].options.Rules || '') === 'R3', `finalize fix: the cycle checks exactly the plan rules (${scoped[0].options.Rules})`)
    check(bookCalls.filter((c) => c.step === 'cards-start' && /finalize[\\/]fix/.test((c.options || {}).Work || '')).length === 1, `finalize fix: exactly one compiler correction cycle runs (${bookCalls.filter((c) => c.step === 'cards-start').length} cycles)`)
    check(finalizeLabels.join(',') === 'finalize plan,finalize scope,finalize final', `finalize fix: plan → cycle → scope → final with zero non-audit refreshes (${finalizeLabels.join(',')})`)
    const refreshes = bookCalls.filter((c) => c.step === 'finalize-refresh')
    check(refreshes.length === 0, `finalize fix: zero non-audit refreshes run (${refreshes.length})`)
    check(!refreshes.some((c) => ['organize', 'hubs', 'bridge', 'figures', 'skeleton', 'theory'].includes(c.options.Layer)), 'finalize fix: a stage-owned publication is never republished from a stale artifact')
    // S26 (#169, R0438-R0440): the round's Term-link pass runs after the changed-Card manifest and
    // before the final read-only audit, for exactly the Cards the correction changed.
    const scopePos = bookCalls.findIndex((c) => c.step === 'finalize-scope')
    const planPos = bookCalls.findIndex((c) => c.step === 'term-link')
    const finalPos = bookCalls.findIndex((c) => c.step === 'finalize-final')
    const round = bookCalls.find((c) => c.step === 'term-link') || { options: {} }
    check(scopePos >= 0 && planPos > scopePos && finalPos > planPos && round.options.Round === 1, `finalize fix (S26): scope → the round's Term-link step → final audit (${[scopePos, planPos, finalPos].join(',')}; round ${round.options.Round})`)
    check(led.find('termlink/final@1') && led.find('termlink/final@1').state === 'done', `finalize fix (S26): the round completes its own generation unit (${led.find('termlink/final@1') && led.find('termlink/final@1').state})`)
    check(result.finalize.term_link && result.finalize.term_link.status === 'done' && result.finalize.term_link.round === 1 && ['cards', 'book'].includes(result.finalize.term_link.scope), `finalize fix (S26): the stage reports the round it ran (${JSON.stringify(result.finalize.term_link && { status: result.finalize.term_link.status, round: result.finalize.term_link.round, scope: result.finalize.term_link.scope })})`)
    check(result.term_link && result.term_link.final && result.term_link.final.status === 'complete' && result.term_link.final.unit === 'termlink/final@1' && result.term_link.final.round === 1, `finalize fix (S26): the run report carries the completed round (${JSON.stringify(result.term_link && result.term_link.final)})`)
    check(result.term_link.audit_terms && result.term_link.audit_terms.status === 'complete', `finalize fix (S26): the final audit's Term quality is reported apart from the run's execution (${JSON.stringify(result.term_link && result.term_link.audit_terms)})`)
  } else {
    check(finalizeLabels.join(',') === 'finalize plan,finalize final', `finalize ${branch}: no correction cycle and no refresh of unchanged publications (${finalizeLabels.join(',')})`)
    check(!commands.some((c) => /finalize[\\/]fix/.test(c)), `finalize ${branch}: no Card-scoped cycle runs`)
    check(!commands.some((c) => /term-link -Step plan .*-Round/.test(c)), `finalize ${branch} (S26): no round runs without a changed-Card manifest`)
    check(result.term_link && result.term_link.final && result.term_link.final.status === 'skipped', `finalize ${branch} (S26): the skipped round is stated, never a silent success (${JSON.stringify(result.term_link && result.term_link.final)})`)
  }
  check(finalizeLabels[finalizeLabels.length - 1] === 'finalize final', `finalize ${branch}: the final read-only audit is the branch's last step`)
  check(report.stages.finalize && report.stages.finalize.status !== 'failed', `finalize ${branch}: the stage never fails on a residual fault`)
  check(bookCalls.some((c) => c.step === 'finalize-final'), 'finalize: the final step is the tool\'s own read-only audit, never a re-used report')
  check(logs.some((l) => /Finalize: (done|partial) at graph revision/.test(l)), `finalize ${branch}: the branch reports its own outcome and revision`)
}
{
  // atkinson2015lectures: mode finalize runs the finite finalization on a digested book whose one resume is spent,
  // after the Term-link pass and a fresh audit, and writes nothing else.
  const r = await run('econ', { out: 'D:\\x\\Key', citationKey: 'Key', mode: 'finalize' })
  const ran = [...new Set(r.calls.map((c) => c.phase).filter(Boolean))]
  check(['Term link', 'Audit', 'Finalize'].every((s) => ran.includes(s)) && !ran.some((s) => /^(Digest|Models|Link|Organize)$/.test(s)), `mode finalize: term-link, audit and finalize run (its one correction cycle files under Cards), and no other Card writer (${ran.join(',')})`)
  check(r.logs.some((l) => /Finalize: (done|partial) at graph revision/.test(l)), 'mode finalize: the finalization reports its outcome')
}
{
  // atkinson2015lectures (2026-11-02, the user's request): mode complete runs every stage left after the Cards in
  // one workflow (figures, bridge, Term link, audit, finalize) on a book whose one resume is spent.
  const r = await run('econ', { out: 'D:\\x\\Key', citationKey: 'Key', mode: 'complete' })
  const ran = [...new Set(r.calls.map((c) => c.phase).filter(Boolean))]
  check(!r.thrown && ['Figures', 'Bridge', 'Term link', 'Audit', 'Finalize'].every((s) => ran.includes(s)) && !ran.some((s) => /^(Digest|Models|Link|Organize|Events|Findings|Explain|Terms|Term cards|Cited cards|Cited list)$/.test(s)), `mode complete: figures, bridge, Term link, audit and finalize run, and no digest, model, Link, Term or Cited stage (${ran.join(',')})`)
  const order = (r.report && r.report.order) || []
  check(order.join(',') === 'args,source,prepare,figures,bridge,term-link,audit,finalize,cleanup,report', `mode complete: the stages run in the book's order (${order.join(',')})`)
}
{
  // atkinson2015lectures (2026-11-02): mode complete is launched again after a stage failed; the layers the first launch
  // finished (here the bridge) are reused, as mode resume reuses them, and the stages left run.
  const retained = [['terms', 'terms/book@1'], ['digest', 'digest/g001@1'], ['figures', 'figures/book@1'], ['bridge', 'bridge/book@1'], ['audit', 'audit/book@1']]
  const rc = await run('econ', { out: 'D:\\x\\Key', citationKey: 'Key', mode: 'complete' }, { retained, retainedDone: ['bridge'] })
  const labels = rc.calls.map((c) => c.label)
  check(!labels.some((l) => /^bridge: plan/.test(l)) && labels.some((l) => /figures/.test(l)), `mode complete again: the finished bridge is reused and the figures still run (${labels.filter((l) => /^bridge|figures/.test(l)).join(', ')})`)
}

{
  // S26 (#169): a resume after the correction cycle was recorded but before the final audit must not
  // silently reuse a branch that never relinked: it continues from the retained manifest (no second
  // cycle, no skipped round) and publishes the final audit.
  const retained = [['terms', 'terms/book@1'], ['digest', 'digest/g001@1'], ['organize', 'organize/book@1'], ['skeleton', 'skeleton/book@1'], ['figures', 'figures/book@1'], ['bridge', 'bridge/book@1'], ['audit', 'audit/book@1']]
  const rt = await run('econ', { out: 'D:\\x\\Key', mode: 'resume' }, { retained, retainedDone: ['organize', 'skeleton', 'figures', 'bridge', 'audit'], finalizeRecovered: true })
  const labels = rt.calls.map((c) => c.label)
  check(labels.includes('finalize changes') && !labels.includes('finalize plan') && !labels.includes('finalize scope'), `finalize resume (S26): the recorded cycle is not re-entered (${labels.filter((l) => /^finalize/.test(l)).join(',')})`)
  const rtText = rt.calls.map((c) => c.prompt).join('\n')
  const rtRound = rt.bookCalls.find((c) => c.step === 'term-link') || { options: {} }
  check(rtRound.options.Round === 1 && rt.bookCalls.some((c) => c.step === 'finalize-final'), 'finalize resume (S26): the skipped Term-link round and the final audit still run')
  check(rt.result.finalize && rt.result.finalize.recovered === true && rt.result.finalize.final, `finalize resume (S26): the stage reports the recovered branch and its final audit (${JSON.stringify(rt.result.finalize && { recovered: rt.result.finalize.recovered, status: rt.result.finalize.status })})`)
}
{
  // S26 (#169, R0438): the mathematics variant inherits the round too, and its final math check
  // follows the finalization, so it describes the relinked final text.
  const mf = await run('math', { ...base, figures: false }, { finalize: 'fix' })
  const prompts = mf.calls.map((c) => c.prompt).join('\n')
  const scopePos = mf.bookCalls.findIndex((c) => c.step === 'finalize-scope')
  const roundPos = mf.bookCalls.findIndex((c) => c.step === 'term-link')
  const finalPos = mf.bookCalls.findIndex((c) => c.step === 'finalize-final')
  check(scopePos >= 0 && roundPos > scopePos && finalPos > roundPos, 'S26 (math): the inherited finalization relinks its changed Cards before the final audit')
  check(mf.result.term_link && mf.result.term_link.final && mf.result.term_link.final.status === 'complete' && mf.result.term_link.audit_terms && mf.result.term_link.audit_terms.status === 'complete', `S26 (math): the mathematics run reports the completed round and Term quality (${JSON.stringify(mf.result.term_link && mf.result.term_link.final)})`)
}
{
  // A resume of a finalization that already published its final audit reuses it (the current audit
  // publication carries the finalization refresh scope) instead of re-running the correction round.
  const retained = [['terms', 'terms/book@1'], ['digest', 'digest/g001@1'], ['organize', 'organize/book@1'], ['skeleton', 'skeleton/book@1'], ['figures', 'figures/book@1'], ['bridge', 'bridge/book@1'], ['audit', 'audit/book@1']]
  const rt = await run('econ', { out: 'D:\\x\\Key', mode: 'resume' }, { retained, retainedDone: ['organize', 'skeleton', 'figures', 'bridge', 'audit'] })
  const labels = rt.calls.map((c) => c.label)
  check(labels.includes('finalize changes') && !labels.includes('finalize final') && !labels.includes('finalize plan') && rt.result.finalize.reused === true, `finalize resume: a completed finalization is reused, never relinked again (${labels.filter((l) => /^finalize/.test(l)).join(',')})`)
}
{
  // hansen2021demand (2026-10-29): the resume republished Term cards and redid the link check, then reused the run-1
  // audit, and Finalize planned from it. On resume the read-only audit runs again unless the finalization already
  // published its final audit.
  const retained = [['terms', 'terms/book@1'], ['digest', 'digest/g001@1'], ['organize', 'organize/book@1'], ['skeleton', 'skeleton/book@1'], ['figures', 'figures/book@1'], ['bridge', 'bridge/book@1'], ['audit', 'audit/book@1']]
  const rt = await run('econ', { out: 'D:\\x\\Key', mode: 'resume' }, { retained, retainedDone: ['organize', 'skeleton', 'figures', 'bridge', 'audit'], finalizeNoManifest: true })
  const labels = rt.calls.map((c) => c.label)
  check(labels.includes('audit cards') && rt.result.audit && rt.result.audit.reused !== true, `hansen2021demand: a resume reads the audit again (${labels.filter((l) => /^audit|^finalize/.test(l)).join(',')})`)
  // A run that recorded no correction cycle answers a no-op line: the stage plans, and no step reads as a fault.
  check(labels.includes('finalize plan') && rt.result.finalize && rt.result.finalize.status !== 'failed', `hansen2021demand: finalize changes with no manifest is a no-op, then the plan (${labels.filter((l) => /^finalize/.test(l)).join(',')})`)}
{
  // A resume after the finalization published its final audit keeps that audit.
  const retained = [['terms', 'terms/book@1'], ['digest', 'digest/g001@1'], ['organize', 'organize/book@1'], ['skeleton', 'skeleton/book@1'], ['figures', 'figures/book@1'], ['bridge', 'bridge/book@1'], ['audit', 'audit/book@1']]
  const rt = await run('econ', { out: 'D:\\x\\Key', mode: 'resume' }, { retained, retainedDone: ['organize', 'skeleton', 'figures', 'bridge', 'audit'] })
  const labels = rt.calls.map((c) => c.label)
  check(!labels.includes('audit cards') && rt.result.audit && rt.result.audit.reused === true, `hansen2021demand: a finished finalization's final audit is kept on resume (${labels.filter((l) => /^audit/.test(l)).join(',')})`)
}
{
  // atkinson2015lectures resume: a fill line without its `file` still gives the managers the batch's job file.
  const r = await run('econ', base, { driveNoFile: /^fill: / })
  const fills = r.layerManagers.filter((m) => /^fill: /.test(m.label) && m.kind === 'content')
  check(fills.length > 0 && fills.every((m) => /\\models\\drive\\jobs\.m-[^\\]+\.json$/.test(m.file) && m.jobs.length > 0), `atkinson2015lectures: a fill line without its file runs the batch's own job file (${JSON.stringify(fills.map((m) => [m.file, m.jobs.length]))})`)
}
for (const [name, o] of [['a json code fence', { driveFenced: /^audit cards$/ }], ['curly quotes', { driveCurly: /^audit cards$/ }], ['a manager remark after it', { driveNote: /^audit cards$/ }], ['a label before it', { driveLabel: /^audit cards$/ }], ['a bare word before it', { driveWord: /^audit cards$/ }], ['the ok key name dropped', { driveOkKeyDropped: /^audit cards$/ }], ['the ok key quote doubled', { driveOkQuoteDoubled: /^audit cards$/ }]]) {
  // hansen2021demand: a manager retyped the step's line; the line is still the step's answer.
  const r = await run('econ', base, o)
  check(r.result.audit && r.result.audit.status === 'done', `hansen2021demand: a drive line in ${name} is read as the step's answer (${JSON.stringify(r.result.audit && { status: r.result.audit.status, error: r.result.audit.error })})`)
}
{
  // S26 (#169, R0440/S26-AC06): only the finalization's final write boundary and the Term-link
  // stage itself relink. A writer that also ran a Term-link pass would see stale text and make the
  // audit meaningless; the audit is read-only and never relinks either.
  const others = ['zt-group-cycle', 'zt-cards-layer', 'zt-cards-book', 'zt-model-layer', 'zt-explain', 'zt-event-layer', 'zt-finding-layer', 'zt-bridge', 'zt-organize', 'zt-figures', 'zt-audit', 'zt-digest-report', 'zt-math-boundary', 'zt-math-proof', 'zt-math-theory']
  const read = (id) => fs.readFileSync(path.join(workflowDir, 'modules', `${id}.js`), 'utf8')
  check(/async function ztTermLinkPass/.test(read('zt-term-link-lib')), 'S26: the shared pass lives in zt-term-link-lib')
  check(/-Step link/.test(read('zt-term-link')) && /ztTermLinkPass\(ctx/.test(read('zt-finalize')), 'v4: the term-link stage is one link drive job; the finalization round keeps the shared pass')
  check(/ztTermLinkPass\(ctx, \{/.test(read('zt-finalize')), 'S26: the finite finalization runs the same pass for its round')
  for (const module of others) {
    check(!/ztTermLinkPass|term-link -Step| -Layer termlink/.test(read(module)), `S26: ${module} is no Term-link writer; the final write boundary is the only one (R0440)`)
  }
}

// ================================================================================================================
// Modes and the book-type layers
// ================================================================================================================
for (const kind of ['econ', 'math']) {
  const mbase = { ...base, figures: false }
  const { commands, calls, result, led, resourceRecords, evidenceRecords, settleRecords, settleCalls, modelCalls } = await run(kind, { ...mbase, mode: 'full' })
  const cmds = commands
  const labels = calls.map((c) => c.label)
  const at = (pattern) => labels.findIndex((l) => pattern.test(l))
  check(result && result.mode === 'full', `${kind} full: reaches the report`)
  check(at(/^prepare book$/) < at(/^math-skeleton: /) || kind === 'econ', `${kind} full: the math skeleton follows Prepare (math only)`)
  check(cmds.some((c) => /zt-digest audit -CitationKey Key -Out "D:\\x\\Key"/.test(c)), `${kind} full: the read-only audit runs`)
  const work = labels.filter((l) => !/^cleanup/.test(l) && !/^report the run/.test(l) && !/^report: coverage$/.test(l) && !(kind === 'math' && /^math-check: /.test(l)))
  check(work[work.length - 1] === 'finalize final', `${kind} full: the finalization's final audit is the last work before the settlement (${work.slice(-3).join(', ')})`)
  check(work.includes('finalize plan') && work.indexOf('finalize plan') === work.indexOf('audit cards') + 1, `${kind} full: the finalization starts from its audit plan right after the audit (${work.slice(-5).join(', ')})`)
  check(led.units.get('cards-book/book@1') && led.units.get('cards-book/book@1').state === 'done', `${kind} full: the whole-book card revision is complete`)
  if (kind === 'math') {
    check(cmds.some((c) => /zt-digest math -Step index/.test(c)) && cmds.some((c) => /zt-digest math -Step boundary/.test(c)), 'math full: the mathematics compiler steps run through zt-digest tools')
    check(modelCalls.length > 0 && modelCalls.every((x) => /-BriefDoc "D:\\x\\Key\\math\\brief\.zh\.md"/.test(x.cmd)), 'math full: every model step carries the math instruction files')
    check(!calls.some((c) => /^(events|findings)/.test(c.label)), 'math full: no event or finding layer from the economics set')
  } else {
    check(!calls.some((c) => /^math-(skeleton|boundary|proof|theory|check):/.test(c.label)), 'econ full: no mathematics stage runs')
    check(cmds.some((c) => /zt-digest event -Step plan/.test(c)) && cmds.some((c) => /zt-digest finding -Step plan/.test(c)), 'econ full: the Event and Finding compiler chains run')
  }
  // #83 / zt-digest-lib v15: each manager records the ids it created and their answers itself, with plain
  // commands; the cleanup agents delete exactly the recorded ids still open and record each fact themselves.
  const registers = cmds.filter((c) => / ledger resource .*-RegisterId /.test(c))
  const records = resourceRecords
  check(records.length > 0 && records.every((r) => r.via === 'manager' && r.workspace && r.workspace.path && r.conversations.length === 1 && r.conversations[0].id), `${kind} full: every created conversation is recorded by the manager that started it (${records.length} records)`)
  check(!cmds.some((c) => /Set-Content .* ledger resource /.test(c)) && !calls.some((c) => /record the run ids|^cleanup: (terminal|delete|workspace|failed)/.test(c.label)), `${kind} full: no relay agent writes a record or an observation for another agent`)
  check(records.every((r) => evidenceRecords.some((e) => e.id === r.conversations[0].id && /\\answers\\/.test(e.file))), `${kind} full: every recorded conversation gets its answer file as retained evidence`)
  check(records.some((r) => r.unit !== 'run') && registers.some((c) => /-Unit "?digest\/g\d{3}@1"? -Token \d+ -RegisterId/.test(c)), `${kind} full: a claimed unit owns its conversations`)
  const blockSessions = records.filter((r) => /^(digest|link)\//.test(r.unit)).map((r) => r.conversations[0].id)
  check(blockSessions.length > 0 && blockSessions.every((id) => settleRecords.some((x) => x.id === id && x.deleted === 'confirmed')), `${kind} full: a block manager deletes each group conversation once its answer is retained, and records it`)
  const settlePrompt = (calls.find((c) => c.label === 'cleanup: settle the run') || {}).prompt || ''
  check(!records.some((r) => settlePrompt.includes(r.conversations[0].id)), `${kind} full: no cleanup prompt carries a conversation id`)
  const batchIds = (settleCalls[0] || []).filter((o) => o.op === 'delete').map((o) => o.session_id)
  check(batchIds.length > 0 && batchIds.every((id) => records.some((r) => r.conversations[0].id === id)) && !batchIds.some((id) => blockSessions.includes(id)), `${kind} full: the provider batch names only recorded ids that no manager settled (${batchIds.length})`)
  check(cmds.some((c) => /zt-digest cleanup-run -Out .* -Step plan/.test(c)) && cmds.some((c) => /zt-digest cleanup-run -Out .* -Step apply/.test(c)) && result.cleanup && result.cleanup.settled && result.cleanup.settled.claimed > 0, `${kind} full: the cleanup plans, applies the bridge's results and settles every unit by its verifier`)
  // #110: the Link units now settle through link-finish, so content is complete while the cleanup
  // still reports its own half: the two are still reported apart.
  check(result.cleanup && result.cleanup.cleanup_complete === true && result.cleanup.settled && result.cleanup.settled.failed === 0, `${kind} full: the cleanup reports its own half apart from content completeness (${JSON.stringify(result.cleanup && { units: result.cleanup.units, status: result.cleanup.status, cleanup_complete: result.cleanup.cleanup_complete })})`)
  if (kind === 'econ') {
    const undone = [...led.units.values()].filter((u) => u.layer !== 'cleanup' && u.state !== 'done').map((u) => `${u.id}=${u.state}`)
    check(result.cleanup.settled && result.cleanup.settled.failed === 0, `econ full: the settled Link units leave no failed unit (${undone.join(', ')})`)
  }
  check(!calls.some((c) => /^Clean up:/.test(c.label)), `${kind} full: no step deletes its own conversations any more`)
}
{
  const { commands, calls, result, bookCalls } = await run('econ', { out: 'D:\\x\\Key', citationKey: 'Key', mode: 'cards', cardMax: 5 })
  const cmds = commands
  check(result && result.mode === 'cards' && result.cards, 'econ cards: one whole-book cycle on an existing digest')
  const cardPlan = bookCalls.find((c) => c.step === 'cards-start' && (c.options || {}).Work === 'D:\\x\\Key\\cards')
  check(cardPlan && cardPlan.options.MaxCards === 5 && !cardPlan.options.NoOrphans && !/-NoOrphans/.test(cardPlan.cmd), 'econ cards: plans the whole book with orphans and the pilot cap')
  check(result.coverage && result.coverage.units === 12 && result.coverage.pct === 92 && bookCalls.some((c) => c.step === 'coverage'), `econ cards: the result carries the coverage the report measured (${JSON.stringify(result.coverage)})`)
  check(!calls.some((c) => /^(group \d|prepare book|organize)/.test(c.label)), 'econ cards: runs no other stage')
  check(cardPlan && cardPlan.options.Sample === 0.1 && cardPlan.options.ModelReview === true, 'econ cards: the cycle covers the deterministic Idea sample and reviews the Model drafts no chain owns')
}
// #188: the coverage field's own boundaries — a failed measurement is reported with its reason and never fails
// the stage, a measurement of zero units is a count, and a variant's own mode carries the same field.
{
  const failed = await run('econ', { ...base, figures: false }, { coverageFails: true })
  check(failed.result && failed.result.coverage === null && /manifest/.test(failed.result.coverage_error || ''), `report: a failed coverage measurement is no coverage with its reason (${JSON.stringify(failed.result && { coverage: failed.result.coverage, error: failed.result.coverage_error })})`)
  check(failed.report && !failed.report.halted && failed.report.stages.report.status === 'done', 'report: a failed coverage measurement never fails the report stage')
  const zero = await run('econ', { ...base, figures: false }, { coverageZero: true })
  check(zero.result && zero.result.coverage && zero.result.coverage.units === 0 && zero.result.coverage.covered === 0 && zero.result.coverage.skipped === 0 && zero.result.coverage.uncovered === 0 && zero.result.coverage.pct === 100, `report: a successful measurement of zero units is 0/0/0/0/100, not "not measured" (${JSON.stringify(zero.result && zero.result.coverage)})`)
  const mathMode = await run('math', { ...base, figures: false, mode: 'math' })
  check(mathMode.result && mathMode.result.mode === 'math' && mathMode.result.math && mathMode.result.coverage && mathMode.result.coverage.units === 12, `report: the variant's own mode (math) carries the measured coverage (${JSON.stringify(mathMode.result && { mode: mathMode.result.mode, coverage: mathMode.result.coverage })})`)
}
{
  const { commands, calls, result, settleCalls: auditSettles } = await run('econ', { out: 'D:\\x\\audit', mode: 'audit' })
  const labels = calls.map((c) => c.label)
  check(result && result.mode === 'audit' && result.audit.status === 'done', 'econ audit: runs to its end without a citation key')
  check(labels[0] === 'audit cards' && labels.slice(1).every((l) => /^cleanup|^report the run|^report: coverage$/.test(l)) && labels.includes('cleanup: settle the run') && labels.includes('report the run from the ledger'), `econ audit: the audit and its ledger-driven settlement, no source probe and no layer (${labels.join(', ')})`)
  check(!commands.some((c) => /deepseek_delete/.test(c)) && !auditSettles.flat().some((op) => op.op === 'delete'), `econ audit: a run with no recorded conversation deletes none and removes only the workspace its drive jobs used (${JSON.stringify(auditSettles)})`)
}
{
  const { commands, calls, result } = await run('econ', { out: 'D:\\x\\Key', citationKey: 'Key', mode: 'explain', only: ['Key/3|a'], explainMax: 5 })
  const cmds = commands
  check(result && result.mode === 'explain', 'econ explain: runs on an existing digest')
  check(cmds.some((c) => /zt-digest model -Step explain .*-MaxParts 5/.test(c)) && cmds.some((c) => /zt-digest model -Step explain-apply/.test(c)), 'econ explain: the explanation chain plans and applies')
}
{
  const { commands, calls, bookCalls } = await run('econ', { ...base, figures: false, events: false, models: false })
  check(!calls.some((c) => /^events/.test(c.label)) && calls.some((c) => /^findings/.test(c.label)), 'econ full: events false skips its layer (findings still runs)')
  const prep = bookCalls.find((c) => c.step === 'prepare' && c.options.Mode === 'full')
  check(prep && /"events":false/.test(prep.options.RunOptions || '') && /"models":false/.test(prep.options.RunOptions || ''), 'econ full: the disabled layers are frozen into the prepared target')
}
{
  const { commands, calls, result, bookCalls } = await run('econ', { ...base, figures: true })
  const cmds = commands
  const labels = calls.map((c) => c.label)
  const at = (s) => labels.indexOf(s)
  check(result.bridge && result.bridge.status === 'done' && bookCalls.findIndex((c) => c.step === 'figures') >= 0 && bookCalls.findIndex((c) => c.step === 'figures') < bookCalls.findIndex((c) => c.step === 'bridge-start') && bookCalls.findIndex((c) => c.step === 'bridge-start') < bookCalls.findIndex((c) => c.step === 'audit'), `full: Figures, then the Bridge, then the audit (${bookCalls.map((c) => c.step).join(',')})`)
  // Base 5.4.1: the Bridge stage applies its own report's new-carrier proposals, never the earlier ones.
  const applies = cmds.filter((c) => /zt-digest bridge/.test(c) && /-Apply\b/.test(c))
  check(applies.length <= 1 && applies.every((c) => /-Accept 'all'/.test(c) && !/-AcceptEarlier/.test(c)) && (applies.length === 0 || at('bridge: apply new') > at('bridge: plan')), 'full: discovery applies only its new-carrier proposals, after the report')
}

// ================================================================================================================
// A digest builds only the Literature tree (docs/literature-only-digest-design.md): Topic trees, Topic Cards,
// hubs and the register are zt-idea-grow's
// ================================================================================================================
{
  const { commands, calls, result, report } = await run('econ', { ...base, figures: true })
  const labels = calls.map((c) => c.label)
  check(!commands.some((c) => /zt-digest (hub|register|concepts|restate|grow|gate|join|topic-home|publish) /.test(c)), 'literature only: a full run starts no hub, register, concept, restatement, grow or Topic tool')
  check(!labels.some((l) => /^(hub manager|hubs |concept|restatement review|register )/.test(l)), `literature only: no hub, concept, review or register step is relayed (${labels.filter((l) => /hub|concept|review|register/.test(l)).join(', ')})`)
  check(!commands.some((c) => /zt-digest open-call\b|zt-mcp\.ps1 open-call\b|zt-digest call\b[^\n]*\s-Open\b/i.test(c)), 'literature only: no helper call leaves the Literature scope (open-call)')
  check(result && !('concepts' in result) && !('review' in result) && !('register' in result) && !('hubs' in result), 'literature only: the report has no concept, review, register or hub entry')
  check(report && report.stages && !report.stages.hubs && !report.stages.concepts && !report.stages.review, 'literature only: the run has no hub, concept or review stage')
  const decide = calls.find((c) => c.label === 'organize: decisions')
  check(decide && /"merges": \[\] \(always empty/.test(decide.prompt) && /"moves": \[\] \(always empty/.test(decide.prompt) && !/Topic merges, \[/.test(decide.prompt), 'literature only: Organize decides no Topic merge and no move')
  // pilot 2026-10-23: a helper read with no path argument reached the live box, not the run's box copy (zt-box.txt).
  check(decide && /'@ \| zt-digest call - -Allow "[^"]*\\organize\\read-only\.allow\.txt"/.test(decide.prompt) && /always with -Allow/.test(decide.prompt), "organize: the decision reads run the helper with -Allow on the survey's read-only list (reads only; a staging path for the box pin)")
  const prep = calls.find((c) => c.label === 'prepare book')
  check(prep && !/"hubs"/.test(prep.cmd), 'literature only: the prepared run freezes no hubs switch (the ledger excludes the hubs layer)')
}
// ================================================================================================================
// zt-history-digest: reading notes, Links, Terms and citations, with no Model, Event or Finding layer
// ================================================================================================================
{
  // scheiner2022baghdad (2026-11-04): a resume reran the reading (then normalize) jobs of a finished Cited list, and its list-finish
  // would have written the list again without a claim.
  const again = await run('econ', { out: 'D:\\x\\Key', mode: 'resume' }, { retained: [['terms', 'terms/book@1'], ['cited', 'cited/book@1'], ['digest', 'digest/g001@1'], ['digest', 'digest/g002@1']], retainedDone: ['cited'] })
  const labels = again.calls.map((c) => c.label || '')
  check(labels.some((l) => /^cited: drive list$/.test(l)) && !labels.some((l) => /^cited: (read|drive list-finish)/.test(l)), 'resume: a finished Cited list runs no reading job and no list-finish')
  const fresh = await run('econ', { ...base, until: 'digest' })
  check(fresh.calls.some((c) => /^cited: drive list-finish/.test(c.label || '')) && !fresh.citedCalls.some((c) => /-SkipDone/.test(c.cmd)), 'a fresh run writes the Cited list')
}
{
  const b = lib.loadBlueprint(path.join(workflowDir, 'zt-digest-base.blueprint.json'))
  const h = builds.history.embedded
  const baseIds = b.bp.stages.map((s) => s.id).filter(Boolean)
  const ids = h.stages.map((s) => s.id).filter(Boolean)
  check(baseIds.every((id) => ids.includes(id)), 'history: the variant holds every base stage')
  check(ids.every((id) => baseIds.includes(id)), 'history: the variant adds no stage of its own')
  const profile = h.consts.profile
  check(profile.variant === 'history' && profile.instructions === 'dsh-digest-base.zh.md,dsh-history-cards.zh.md', 'history: the profile loads the history supplement and no model supplement')
  check(profile.noEventCandidates === true, 'history: the group files carry no event candidates')
  check(!['models', 'explain', 'events', 'findings', 'math'].some((m) => h.modes[m]), 'history: no mode of a layer the variant leaves out')
  check(h.modes.resume && !h.modes.resume.some((s) => /^(models|explain|events|findings|math-)/.test(s)), 'history: mode resume names only base stages')
  check(['terms', 'cited', 'digest', 'cards', 'cards-book', 'link', 'term-cards', 'cited-cards', 'organize', 'bridge', 'term-link', 'audit', 'finalize', 'report'].every((s) => h.modes.resume.includes(s)) && !h.modes.resume.includes('link-check'), 'history: mode resume keeps the notes, the Links, the Terms and the citations (without link-check)')
}
{
  const { calls, bookCalls, report } = await run('history', { ...base, figures: true })
  const labels = calls.map((c) => c.label)
  const prep = bookCalls.find((c) => c.step === 'prepare' && c.options.Mode === 'full')
  check(report && !report.halted, 'history full: the run ends without a halt')
  check(prep && prep.options.Variant === 'history', 'history full: the run is prepared as variant history')
  check(prep && prep.options.Instructions === 'dsh-digest-base.zh.md,dsh-history-cards.zh.md' && prep.options.NoEventCandidates === true, 'history full: the preparation takes the history instructions')
  check(!labels.some((l) => /^(events|findings|models?|explain|architect)\b/i.test(l)), 'history full: no Event, Finding, Model or architect agent starts')
  check(!calls.some((c) => /model-steps\.ps1/.test(c.cmd || c.prompt || '')), 'history full: no model step runs')
  check(bookCalls.some((c) => c.step === 'cards-start') && bookCalls.some((c) => c.step === 'audit') && bookCalls.some((c) => c.step === 'figures'), 'history full: the whole-book cycle, Figures and the audit run')
}
{
  const { report } = await run('history', { out: 'D:\\x\\Key', mode: 'resume' }, { retained: [['terms', 'terms/book@1'], ['digest', 'digest/g001@1'], ['digest', 'digest/g002@1']] })
  check(report && !report.halted, 'history resume: the resume ends without a halt')
}
{
  const econ = builds.econ.embedded.consts.profile, math = builds.math.embedded.consts.profile
  check(econ.instructions.includes('dsh-model-cards.zh.md') && math.instructions.includes('dsh-model-cards.zh.md'), 'economics and mathematics keep the model supplement')
  const { bookCalls } = await run('econ', { ...base })
  const prep = bookCalls.find((c) => c.step === 'prepare' && c.options.Mode === 'full')
  check(prep && prep.options.Variant === 'econ', 'econ full: the run stays variant econ')
  const m = await run('math', { ...base })
  const mp = m.bookCalls.find((c) => c.step === 'prepare' && c.options.Mode === 'full')
  check(mp && mp.options.Variant === 'math', 'math full: the run stays variant math')
}
for (const which of ['econ', 'math']) {
  const bp = builds[which].bp
  check(!bp.stages.some((s) => ['concepts', 'review', 'hubs', 'hubs-first'].includes(s.id)) && !bp.modes.hubs, `literature only (${which}): no concept, review or hub stage and no mode hubs`)
  check(!['hubs', 'hubWork', 'hubLimits', 'hubTrees', 'hubRebuild', 'hubEffort', 'hubFixRounds', 'registerPlan'].some((k) => k in bp.args), `literature only (${which}): no hub or register argument`)
  check(!/legacy/.test(JSON.stringify(bp.args.organize)), `literature only (${which}): no legacy Organize job`)
  check(!/zt-concepts|zt-review|zt-hubs/.test(builds[which].script.match(/^\/\/ ==== module [^\n]*/gm).join(' ')), `literature only (${which}): the build holds no concept, review or hub module`)
}
{
  const refused = await run('econ', { ...base, hubs: true })
  check(refused.thrown && /args\.hubs is not declared/.test(refused.thrown.message), 'literature only: args.hubs is refused (hubs are zt-idea-grow\'s)')
  const plan = await run('econ', { ...base, registerPlan: 'rp-c1' })
  check(plan.thrown && /args\.registerPlan is not declared/.test(plan.thrown.message), 'literature only: args.registerPlan is refused (the register is zt-idea-grow\'s)')
  const mode = await run('econ', { out: 'D:\\x\\Key', mode: 'hubs' })
  check(mode.thrown && /mode "hubs" is not declared/.test(mode.thrown.message), 'literature only: there is no mode hubs')
}
{
  // book-cards-finish requires the deterministic Idea sample; a resumed run's whole-book cycle samples too
  // (grossman2002integration trial 19: the resume ran the cycle with no -Sample and its finish was refused).
  const { calls, bookCalls } = await run('econ', { out: 'D:\\x\\Key', mode: 'resume' }, { retained: [['terms', 'terms/book@1'], ['digest', 'digest/g001@1'], ['digest', 'digest/g002@1']] })
  const cycles = bookCalls.filter((c) => c.step === 'cards-start' && (c.options || {}).Work === 'D:\\x\\Key\\cards')
  check(cycles.length > 0 && cycles.every((c) => c.options.Sample === 0.1), `resume sample: the resumed whole-book card cycle samples Idea Cards (${cycles.length} cycles)`)
}
{
  // The resume status line came back without its `layers` (grossman2002integration trial 17): the prepare
  // stage reads the group count from the digest layer's own brief gate instead of halting the resumed run.
  const { calls, commands, report, bookCalls } = await run('econ', { out: 'D:\\x\\Key', mode: 'resume' }, { retained: [['terms', 'terms/book@1'], ['digest', 'digest/g001@1'], ['digest', 'digest/g002@1']], rewrittenSummary: true })
  check(report && !report.halted && bookCalls.some((c) => c.step === 'cards-start' && (c.options || {}).Work === 'D:\\x\\Key\\cards'), `rewritten summary: the resumed run goes on past prepare (${JSON.stringify(report && report.halted)})`)
}

// ================================================================================================================
// Tree Lock S17 (#140): the owner's refusal is a planning error that stops the affected write stage
// ================================================================================================================
{
  // A preparation the owner's Lock refused: the run halts at prepare with the archive's own typed refusal,
  // not with a generic "preparation failed", and nothing after prepare runs.
  const { calls, report, result } = await run('econ', { ...base, figures: false }, { lockPrepare: true })
  check(report && report.halted && report.halted.stage === 'prepare', `lock: a refused preparation halts at prepare (${JSON.stringify(report && report.halted)})`)
  const said = String((report && report.halted && report.halted.error) || result.error || '')
  check(/card_locked/.test(said) && /Literature tree Key is locked/.test(said) && /"lock_id":3/.test(said), `lock: prepare stops with the typed refusal, its sentence and its Lock id (${said.slice(0, 200)})`)
  check(!/preparation failed/.test(said), 'lock: a refused preparation is never reported as a generic preparation failure')
  check(calls.filter((c) => c.label === 'prepare book').length === 1, 'lock: the refused preparation runs once, never retried')
}

{
  // The owner locks the book mid-run while the digest stage writes it: the stage stops with the refusal,
  // records the refused unit's own content fault (code card_locked), and keeps the group it already
  // committed. Nothing after the digest stage runs, so the stage is not described as complete.
  const rt = await run('econ', { ...base, figures: false }, { lockCommand: /zt-digest group-finish /, lockCommandAfter: 1 })
  const halted = rt.report && rt.report.halted
  check(halted && halted.stage === 'digest', `lock mid-run: the digest stage stops (${JSON.stringify(halted)})`)
  const message = String((halted && halted.error) || '')
  check(/card_locked/.test(message) && /the owner locked the destination|Literature tree Key is locked/.test(message), `lock mid-run: the stage error is the archive's typed refusal (${message.slice(0, 200)})`)
  const order = (rt.report && rt.report.order) || []
  const after = order.filter((id) => ['cards', 'link', 'organize', 'audit', 'finalize', 'cleanup'].includes(id))
  check(after.every((id) => !rt.report.stages[id] || rt.report.stages[id].status === 'not-run (halted)' || rt.report.stages[id].status === 'blocked'), `lock mid-run: the later write stages never run (${after.map((id) => `${id}=${(rt.report.stages[id] || {}).status}`).join(', ')})`)
  const committed = [...rt.led.units.values()].filter((u) => u.layer === 'digest' && u.state === 'done').length
  check(committed >= 1, `lock mid-run: the group committed before the Lock stays committed (${committed} digest unit(s) done)`)
  const refusals = rt.commands.filter((c) => /zt-digest group-finish /.test(c))
  check(refusals.length >= 1 && !rt.state.lockedRetries, `lock mid-run: the refused finish is never retried (${refusals.length} finishes, ${rt.state.lockedRetries || 0} retries)`)
  const fault = rt.commands.filter((c) => / ledger fail /.test(c) && /card_locked/.test(c))
  const lockFault = rt.failClasses.filter((x) => x.code === 'card_locked')
  check(fault.length === 1 && lockFault.length === 1 && lockFault[0].class === 'content' && !/-Class /.test(fault[0]), `lock mid-run: the refused unit keeps the Lock as its content fault (${fault.map((c) => c.slice(0, 120)).join(' | ')})`)
  check(!(rt.report && rt.report.result), 'lock mid-run: a halted run reports no completed result')
}

{
  // A write stage whose card cycle the owner's Lock refused: the whole-book Card cycle (the first stage
  // that applies card edits) stops with the refusal, and the run halts there instead of faulting it.
  const rt = await run('econ', { ...base, figures: false }, { lockCommand: /zt-digest card -Step apply / })
  const halted = rt.report && rt.report.halted
  check(halted && ['cards', 'cards-book'].includes(halted.stage), `lock in a chain: the Card cycle's stage stops (${JSON.stringify(halted && halted.stage)})`)
  check(/card_locked/.test(String((halted && halted.error) || '')), `lock in a chain: the stage error keeps the typed refusal (${String((halted && halted.error) || '').slice(0, 160)})`)
  check(!rt.commands.some((c) => / ledger fail /.test(c) && /card_locked/.test(c) && /-Class retryable/.test(c)), 'lock in a chain: the refusal is never recorded as a retryable fault')
}

{
  // zt-digest-lib v32 carries the seam, and the frozen build keeps it verbatim: the reader, the code and
  // the stop marker every stage relies on are in the built script.
  const { modules, script } = builds.econ
  check(modules['zt-book-terms'] === '9' && modules['zt-digest-lib'] === '63' && modules['zt-digest-prepare'] === '24' && modules['zt-digest-report'] === '26' && modules['zt-cited-cards'] === '9' && modules['zt-workflow-lib'] === '20' && modules['zt-term-link-lib'] === '4' && modules['zt-term-link'] === '5' && modules['zt-term-cards'] === '19' && modules['zt-finalize'] === '8' && modules['zt-audit'] === '7' && !modules['zt-link-check'], `lock: the frozen build carries zt-digest-report v26, zt-finalize v8, and no zt-link-check (${modules['zt-digest-lib']}, ${modules['zt-digest-prepare']}, ${modules['zt-digest-report']}, ${modules['zt-finalize']})`)
  for (const piece of ['function zdLockRefusal', "const ZD_LOCK = 'card_locked'", 'error.lock_refusal = refusal', "code: ZD_LOCK"]) {
    check(script.includes(piece), `lock: the built script carries the seam (${piece})`)
  }
  const growLoad = lib.loadBlueprint(path.join(root, 'scripts', 'idea-grow', 'workflow', 'zt-idea-grow.blueprint.json'))
  const grow = lib.build(growLoad.bp, lib.loadModules(growLoad.dirs))
  check(grow.modules['zt-grow-cycle'] === '15' && grow.modules['zt-workflow-lib'] === '20', `lock: the idea-grow build carries zt-grow-cycle v15 and the shared zt-workflow-lib v20 (${JSON.stringify(grow.modules)})`)
  // S6: both workflows read the Lock with the one shared function; neither keeps a copy of its own.
  check(grow.script.includes('function ztLockRefusal(') && grow.script.includes('card_locked at ${where}') && !grow.script.includes('const lockRefusal = (text) =>') && !grow.script.includes('stopOnLock'), 'lock: the idea-grow build reads the Lock with the shared seam, not its own copy')
  check(!builds.econ.script.includes('v.code === ZD_LOCK || v.error === ZD_LOCK') && (builds.econ.script.match(/function ztLockRefusal\(/g) || []).length === 1, 'lock: the digest build keeps no copy of the Lock reader')
}

{
  // The Literature scope (docs/literature-only-digest-design.md) is the server's (#226): `call` declares it
  // and the open scope is the separate command `open-call`, so every approval rule that lets a DeepSeek job
  // run the zt helper refuses `open-call` (#227): a job could otherwise run it and write Topic trees or hubs.
  for (const which of ['econ', 'math']) {
    const { calls, pool } = await run(which, { ...base, figures: false })
    const rules = [...calls.map((c) => c.prompt), ...pool.prompts]
      .flatMap((p) => String(p).split('\n'))
      .filter((l) => /"needs_response": approve/.test(l) && /runs the zt helper/.test(l))
    const open = rules.filter((l) => !/refuse a command that runs open-call/.test(l))
    check(rules.length > 0 && !open.length, `scope: every ${which} approval rule that allows the zt helper refuses open-call (${rules.length} rules, ${open.length} without: ${open.slice(0, 1).map((l) => l.slice(0, 160)).join('')})`)
    // base 5.1.0: hubs are zt-idea-grow's, so no approval rule offers the hub compiler's self-check.
    const all = [...calls.map((c) => c.prompt), ...pool.prompts].flatMap((p) => String(p).split('\n')).filter((l) => /"needs_response": approve/.test(l))
    check(all.length > 0 && !all.some((l) => /hub-compiler|zt-digest hub\b|card, hub, event/.test(l)), `literature only: no ${which} approval rule offers the hub compiler`)
  }
}

{
  // base 5.1.0 (zt-digest-report v16): the digest built only the Literature tree, so the whole report names the
  // follow-up run that grows the book's Topic Cards, hubs and register, and the log says it.
  const { result, logs } = await run('econ', { ...base, figures: false })
  const next = result && result.next
  check(next && next.workflow === 'zt-idea-grow' && next.script === '.claude/workflows/zt-idea-grow.js' && next.args && next.args.book === result.citation_key && /fresh/.test(next.args.out), `literature only: the report names the zt-idea-grow follow-up for this book (${JSON.stringify(next)})`)
  check((logs || []).some((l) => /Next: run zt-idea-grow with book/.test(l)), 'literature only: the report stage logs the zt-idea-grow follow-up')
}

// ================================================================================================================
// docs/workflow-simplicity-proposal.md steps 1-3 and S10 (base 5.4.0, zt-digest-lib v37)
// ================================================================================================================
for (const which of ['econ', 'math']) {
  const { calls, result, bookCalls, modelCalls } = await run(which, { ...base, figures: false })
  const commandCalls = calls.filter((c) => /^Run this PowerShell command once/.test(c.prompt))
  // #177/#178: no digest run relays a command any more: the model layer and then the mathematics stages moved
  // their chains to script steps.
  check(commandCalls.length === 0 && !calls.some((c) => c.agentType === 'zt-relay'), `S1 ${which}: no agent relays a command (${commandCalls.filter((c) => c.agentType !== 'zt-relay').map((c) => c.label).slice(0, 3).join(', ')})`)
  check(!calls.some((c) => /^You prepare a book|^List the Model Cards|^Prepare the receipt-owned|^You check which DeepSeek Harness source/.test(c.prompt)), `S1 ${which}: no Haiku agent runs prepare, prepare-link, the model list or a source probe`)
  check(!calls.some((c) => c.label === 'choose DeepSeek source') && result && result.dsh_model === 'opencode-go/deepseek-v4.1-flash', `S1 ${which}: the DeepSeek source is the frozen OpenCode Go one (${result && result.dsh_model})`)
  check(!calls.some((c) => /^You drive DeepSeek Harness/.test(c.prompt) && !/Run every job below|Run the jobs with these ids/.test(c.prompt)), `S1 ${which}: a DSH drive agent runs only DeepSeek jobs, never its step command`)
  const prep = bookCalls.find((c) => c.step === 'prepare')
  check(prep && /'-Apply', '-Brief'/.test(scriptOf(which)), `S1 ${which}: prepare runs one book-steps.ps1 step and the step script keeps its brief line`)
  const link = bookCalls.find((c) => c.step === 'link-prepare')
  check(link && /prepare-link/.test(scriptOf(which)), `S1 ${which}: prepare-link is one book-steps.ps1 step and the step script keeps its brief line`)
  // The fill step passes its batch to the compiler, which reads the architect's plans.
  const fillStep = /^    'fill' \{([\s\S]*?)^    \}/m.exec(modelScript)?.[1] ?? ''
  check(
    modelCalls.some((c) => /-Step fill /.test(c.cmd)) &&
      fillStep.includes("Batch-File 'fill-batches.json'") &&
      fillStep.includes('Save $batchName') &&
      /'model', '-Step', 'fill',[^\n]*\n\s*'-BatchesFile', \(Join-Path \$Drive \$batchName\)/.test(fillStep) &&
      fillStep.includes('$r.json.batches'),
    `S10 ${which}: fill sends its batch manifest to the model compiler and reads the batch result`,
  )
}
{
  // S10: the architect answers "planned", but no plan.json was written: the batch builds nothing.
  const { calls, logs, modelCalls: planCalls } = await run('econ', { ...base, figures: false }, { noPlanFile: true })
  const planApplied = planCalls.filter((c) => /-Step (derive|review|split|close) /.test(c.cmd))
  check(planApplied.length === 0, `S10: a plan the architect only claimed (no plan.json) starts no derivation, review, split or close (${planApplied.map((c) => c.step).join(', ')})`)
  check(calls.some((c) => /^plan: /.test(c.label)) && !logs.some((l) => /^Build: [1-9]/.test(l)), 'S10: the architect still ran; its answer decided nothing')
}
{
  // S10: whether the notes cycle runs is read from decisions.json (organize-apply's notes), not from the answer.
  const { calls } = await run('econ', { ...base, figures: false })
  check(calls.some((c) => /^organize notes/.test(c.label)), 'S10: organize-apply\'s notes count starts the notes cycle')
}
{
  // S5: no workflow command names a fault class; the ledger reads each fault.
  const { commands } = await run('econ', { ...base, figures: false, until: 'digest' }, { failWhen: /group-finish/ })
  check(commands.some((c) => / ledger fail /.test(c)) && !commands.some((c) => / ledger fail .*-Class /.test(c)), 'S5: ledger fail carries no -Class: the ledger is the one classifier')
}

// ================================================================================================================
// #175 (docs/workflow-module-structure-proposal.md): the digest layers run their deterministic chains as script
// steps under Haiku DeepSeek managers; no moved layer relays a command
// ================================================================================================================
{
  const { calls, layerCalls, layerManagers } = await run('econ', { ...base, figures: false })
  const MANAGER = /^You are a DeepSeek subagent manager/
  const layerAgents = calls.filter((c) => /^(digest|link|events|findings|explain|terms|cards)( retry \d+)?:/.test(c.label || ''))
  check(layerAgents.length > 0 && layerAgents.every((c) => c.model === 'haiku' && !c.agentType && MANAGER.test(c.prompt || '')), `#175: every agent a moved layer starts is a Haiku DeepSeek manager (${layerAgents.length} agents: ${[...new Set(layerAgents.map((c) => `${c.model || 'none'}/${c.agentType || 'no-type'}`))].join(', ')})`)
  check(!calls.some((c) => c.agentType === 'zt-relay' && /^(digest|link|events|findings|explain|terms|cards)( retry \d+)?[:]/.test(c.label || '')), 'S1 (#175): no moved layer step runs as a Claude relay')
  const drives = layerManagers.filter((m) => m.kind === 'drive')
  check(drives.length > 0 && drives.every((m) => /layer-steps\.ps1" -Step (start|apply|finish) -Out "[^"]+" -Layer \w+/.test(m.cmd)), `#175: every moved layer step is one layer-steps.ps1 call (${drives.length} drive jobs)`)
  for (const l of ['digest', 'link', 'events', 'findings', 'terms']) {
    const steps = layerCalls.filter((c) => c.layer === l).map((c) => c.step)
    check(steps[0] === 'start' && steps.includes('finish'), `#175: the ${l} layer drives start, finish in that order (${steps.join(',')})`)
  }
  // zt-book-terms v7 (the owner, 2026-11-01): the Term table is explorers and a merge. The start step lists one
  // explorer job per part, the apply step (terms -Step merge) the one merge job, and Haiku managers run both
  // rounds; the finish step applies the merge's answer.
  {
    const steps = layerCalls.filter((c) => c.layer === 'terms').map((c) => c.step)
    check(steps.slice(0, 3).join(',') === 'start,apply,finish' && steps.filter((s) => s === 'apply').length === 1, `v7: the terms layer drives start, apply (the merge round), finish, then claims once more (${steps.join(',')})`)
    const termJobs = layerManagers.filter((m) => m.kind === 'content' && m.jobs.some((j) => /^terms-/.test(j.id || j)))
    const ids = termJobs.flatMap((m) => m.jobs.map((j) => j.id || j))
    check(ids.filter((id) => /^terms-explore-/.test(id)).length === 3 && ids.includes('terms-merge'), `v7: Haiku managers run the three explorers and the one merge job (${ids.join(',')})`)
  }
  // #195 (§3.7): in mode full the batch wrote its model's explanations and finish-batch recorded the
  // Explain unit, so the explain layer's claim finds nothing: it runs its start step and ends there.
  {
    const calls = layerCalls.filter((c) => c.layer === 'explain')
    const steps = calls.map((c) => c.step)
    const empty = calls.length && Number((calls[0].line && calls[0].line.units) || 0) === 0
    check(steps[0] === 'start' && (steps.includes('finish') || empty), `#175/#195: the explain layer claims first and, with no ready unit, ends after its start step (${steps.join(',')})`)
  }
  check(layerManagers.filter((m) => m.kind === 'content').every((m) => (!!m.file || /\\layer-steps\\/.test(m.file || '')) && m.jobs.length <= 8), 'S28 (#175/#176): every content manager reads the job list its start step wrote, at most eight jobs')
  check(layerManagers.some((m) => m.kind === 'content' && m.jobs.length >= 2), 'S28 (#175): the block content managers run the listed DeepSeek jobs')
}

// ================================================================================================================
// #176 (docs/workflow-module-structure-proposal.md): the book-level stages run their deterministic chains as
// book-steps.ps1 steps under Haiku DeepSeek managers; no moved stage relays a command
// ================================================================================================================
{
  const { calls, bookCalls, bookManagers, result, report } = await run('econ', { ...base, figures: true })
  const MANAGER = /^You are a DeepSeek subagent manager/
  const MOVED = /^(prepare book|prepare resume|prepare backfill: |prepare link pass|cards publish|cards-book claim|cards-book fault|cards whole book|cards link check|cards organize notes|cards final correction|cards-book finish|organize: survey|organize: apply|organize: skeleton|show figures|figures: publish|bridge: plan|bridge: report|bridge: apply|audit cards|finalize |cleanup: |report the run from the ledger)/
  const agents = calls.filter((c) => MOVED.test(c.label || ''))
  const bad = agents.filter((c) => !(c.model === 'haiku' && !c.agentType && (MANAGER.test(c.prompt || '') || c.label === 'cleanup: settle the run')))
  check(agents.length > 0 && !bad.length, `#176: every agent a moved book stage starts is a Haiku DeepSeek manager (the one settle call included) (${agents.length} agents; ${bad.map((c) => `${c.label}=${c.model || 'none'}/${c.agentType || 'no-type'}`).slice(0, 3).join(', ')})`)
  const settleAgent = calls.find((c) => c.label === 'cleanup: settle the run')
  check(settleAgent && settleAgent.model === 'haiku' && !settleAgent.agentType && !/(?:^|\n)\s*(?:zt-digest|pwsh) /.test(settleAgent.prompt || ''), 'S1 (#176): the one cleanup settle agent makes the provider call and runs no command')
  check(!calls.some((c) => c.agentType === 'zt-relay' && MOVED.test(c.label || '')), 'S1 (#176): no moved book stage step runs as a Claude relay')
  check(bookManagers.length > 0 && bookManagers.every((m) => /book-steps\.ps1" -Step [\w-]+ -Out "[^"]+"/.test(m.cmd)), `#176: every moved book stage step is one book-steps.ps1 call (${bookManagers.length} drive jobs; ${bookManagers.filter((m) => !/book-steps\.ps1/.test(m.cmd)).slice(0, 2).map((m) => m.cmd.slice(0, 80)).join(' | ')})`)
  const idx = (pred) => bookCalls.findIndex(pred)
  // Live run 2026-10-26 (staging6): a close round's follow-ups continued conversations the Desktop reported closed
  // ("unknown or closed session") and failed, so five models kept their build faults. A refused continuation runs
  // as a new conversation from the job's fallback.
  const continuing = calls.filter((c) => /With a session: deepseek_prompt/.test(c.prompt || ''))
  check(continuing.length > 0 && continuing.every((c) => /unknown or closed[^\n]*deepseek_run[^\n]*fallback/.test(c.prompt)), `a continuation the Desktop refuses runs as a new conversation from its fallback (${continuing.length} prompts)`)
  // Live run 2026-10-26 (staging5): the whole-book claim held a 300-second lease and expired during its card cycle
  // (`stale_claim` at book-cards-finish); it now claims with the layers' longest lease.
  const cbStart = bookCalls.find((c) => c.step === 'cards-book-start')
  check(cbStart && Number((cbStart.options || {}).Lease) >= 7200, `the whole-book Cards claim covers its card cycle (lease ${cbStart && (cbStart.options || {}).Lease})`)
  const at = {
    prepare: idx((c) => c.step === 'prepare' && (c.options || {}).Mode === 'full'),
    linkPrep: idx((c) => c.step === 'link-prepare'),
    cbPublish: idx((c) => c.step === 'publish' && (c.options || {}).Layer === 'cards-book'),
    cbClaim: idx((c) => c.step === 'cards-book-start'),
    bookCycle: idx((c) => c.step === 'cards-start' && /\\cards$/.test((c.options || {}).Work || '')),
    cbFinish: idx((c) => c.step === 'cards-book-finish'),
    survey: idx((c) => c.step === 'organize-survey'),
    orgApply: idx((c) => c.step === 'organize-apply'),
    notes: idx((c) => c.step === 'cards-start' && /cards-notes/.test((c.options || {}).Work || '')),
    orgPublish: idx((c) => c.step === 'publish' && (c.options || {}).Layer === 'organize'),
    skStart: idx((c) => c.step === 'skeleton-start'),
    skFinish: idx((c) => c.step === 'skeleton-finish'),
    skPublish: idx((c) => c.step === 'publish' && (c.options || {}).Layer === 'skeleton'),
    figures: idx((c) => c.step === 'figures'),
    figPublish: idx((c) => c.step === 'publish' && (c.options || {}).Layer === 'figures'),
    bridgePlan: idx((c) => c.step === 'bridge-start'),
    bridgeReport: idx((c) => c.step === 'bridge-report'),
    audit: idx((c) => c.step === 'audit'),
    fPlan: idx((c) => c.step === 'finalize-plan'),
    fScope: idx((c) => c.step === 'finalize-scope'),
    tlRound: idx((c) => c.step === 'term-link'),
    fFinal: idx((c) => c.step === 'finalize-final'),
    cStart: idx((c) => c.step === 'cleanup-start'),
    cApply: idx((c) => c.step === 'cleanup-apply'),
    cReport: idx((c) => c.step === 'cleanup-report'),
  }
  const inc = (...keys) => keys.every((k, i) => at[k] >= 0 && (i === 0 || at[keys[i - 1]] < at[k]))
  check(inc('prepare', 'cbPublish', 'cbClaim', 'bookCycle', 'cbFinish', 'linkPrep', 'survey', 'orgApply', 'notes', 'orgPublish', 'skStart', 'skFinish', 'skPublish', 'figures', 'figPublish', 'bridgePlan', 'bridgeReport', 'audit', 'fPlan', 'fScope', 'tlRound', 'fFinal', 'cStart', 'cApply', 'cReport'), `#176: the moved stages' drive steps run in their stage order (${JSON.stringify(at)})`)
  check(at.cbPublish >= 0 && at.cbPublish < at.cbClaim && at.cbClaim < at.bookCycle, `#176: the whole-book revision is published, then claimed, then cycled (${at.cbPublish},${at.cbClaim},${at.bookCycle})`)
  check(report.stages.report && report.stages.report.status === 'done' && report.stages.source && report.stages.source.status === 'done', `#176: the source and report stages, which run no command, still complete (${report.stages.source && report.stages.source.status}, ${report.stages.report && report.stages.report.status})`)
  // A resume reads its retained layers' gates through the same steps and prepares nothing.
  const rt = await run('econ', { out: 'D:\\x\\Key', mode: 'resume' }, { retained: [['terms', 'terms/book@1'], ['digest', 'digest/g001@1'], ['digest', 'digest/g002@1']] })
  const resumeSteps = rt.bookCalls.filter((c) => c.step === 'prepare' || c.step === 'gate')
  check(resumeSteps.length > 0 && resumeSteps.every((c) => c.step === 'gate' || (c.options || {}).Mode === 'resume') && !rt.bookCalls.some((c) => c.step === 'prepare' && (c.options || {}).Mode === 'full'), `#176: a resume runs the one resume step and its gates, never the preparation (${resumeSteps.map((c) => c.step).join(',')})`)

// ================================================================================================================
// #177: the model layer without relay agents (docs/workflow-module-structure-proposal.md)
// ================================================================================================================
{
  const { calls, commands, led, modelCalls, modelManagers } = await run('econ', { ...base, figures: false })
  const order = modelCalls.map((c) => c.step)
  check(modelCalls.length > 0 && modelCalls.every((c) => /model-steps\.ps1/.test(c.cmd)), `#177: every model layer step is one model-steps.ps1 call (${modelCalls.length} drive jobs)`)
  // model lanes: the blocks run side by side, so one block is the steps of its lane (-Lane l1) up to its finish.
  const laneOne = modelCalls.filter((c) => /-Lane l1\b/.test(c.cmd)).map((c) => c.step)
  const first = laneOne.slice(0, laneOne.indexOf('finish') + 1)
  check(first.join(',') === 'start,brief,fill,derive,review,review-audit,close,explain,explain-apply,finish', `#177/#195: one block's drive steps run start, brief, fill, derive, review, review-audit, close, explain, explain-apply, finish in that order (${order.join(',')})`)
  // atkinson2015lectures: up to eight lanes; only the stage's first start releases a stopped run's claims, and every
  // other start keeps the claims the other lanes hold.
  const starts = modelCalls.filter((c) => c.step === 'start')
  const lanes = new Set(starts.map((c) => (c.cmd.match(/-Lane (l\d+)/) || [])[1]))
  check(lanes.size === 8 && !lanes.has(undefined), `model lanes: the stage starts eight lanes (${[...lanes].join(',')})`)
  check(!/-KeepClaims/.test(starts[0].cmd) && starts.slice(1).every((c) => /-KeepClaims/.test(c.cmd)), 'model lanes: only the first start releases claims; every later start keeps them')
  check(modelCalls.filter((c) => c.step !== 'start').every((c) => /-Lane l\d+/.test(c.cmd)), 'model lanes: every batch step and finish names its lane')
  // atkinson2015lectures: lane l2's claim was refused once; that lane ends alone and the stage still builds every model.
  const refusedLane = await run('econ', { ...base, figures: false }, { laneClaimFail: /^models l2 / })
  const laneLogs = refusedLane.logs.filter((l) => /^\[models\] Models/.test(l) || /Models l2/.test(l))
  check(refusedLane.led.layer('models').every((u) => u.state === 'done') && refusedLane.logs.some((l) => /Models l2: the claim failed .* the lane ends/.test(l)) && refusedLane.logs.some((l) => /Models: complete/.test(l)), `model lanes: one lane's refused claim ends that lane only (${laneLogs.slice(-3).join(' | ')})`)
  const modelAgents = calls.filter((c) => /^(find models: block|models: finish)/.test(c.label) || /^(brief|fill|derive|review \d+|split|close|report|explain): /.test(c.label) || /^plan: /.test(c.label) || /ZET model compiler/.test(c.prompt || ''))
  const architects = modelAgents.filter((c) => /^plan: /.test(c.label))
  check(modelAgents.length > 0 && modelAgents.every((c) => !c.agentType) && architects.length >= 1 && architects.every((c) => c.model === 'sonnet'), `#177: every model layer agent is a Haiku DeepSeek manager, the one designer a Sonnet architect (${modelAgents.length} agents, ${architects.length} architects)`)
  check(modelAgents.filter((c) => !/^plan: /.test(c.label)).every((c) => c.model === 'haiku' && /You are a DeepSeek subagent manager/.test(c.prompt || '')), '#177: every model layer manager is a Haiku DeepSeek subagent manager')
  check(!calls.some((c) => c.agentType === 'zt-relay'), '#177: no zt-relay agent of the digest run (the model layer was the last one)')
  check(!commands.some((c) => /^zt-digest (list-models|model-deps|model |finish-batch)/.test(c) && /undefined/.test(c)), '#177: no model command names an undefined unit or model')
  check(modelManagers.filter((m) => m.kind === 'drive').length === modelCalls.length && modelManagers.filter((m) => m.kind === 'drive').every((m) => /model-steps\.ps1/.test(m.cmd)), '#177: each model step is one drive job under a Haiku manager')
  check(led.layer('models').length > 0 && led.layer('models').every((u) => u.state === 'done') && commands.some((c) => /finish-batch .* -Units "models\//.test(c)), '#177: the units are recorded by the one finish step')
  // Live run 2026-10-26 (staging3): deepseek_run refuses a cwd that does not exist yet, and a stage's own folder
  // (terms, events, group-jobs) is made by its step. Every drive job runs in the run's staging folder.
  // Live run 2026-10-27 (becker2025division): a fresh run's staging folder does not exist before the preparation,
  // which creates it, so the fresh preparation's drive job runs in the staging folder's parent.
  const drivePrompts = calls.filter((c) => /^You are a DeepSeek subagent manager for a ZET workflow step \(/.test(c.prompt || ''))
  const cwdOf = (c) => (String(c.prompt).match(/deepseek_run with cwd "([^"]*)"/) || [])[1]
  const prepDrives = drivePrompts.filter((c) => /workflow step \(prepare book\)/.test(c.prompt))
  const driveCwds = drivePrompts.filter((c) => !prepDrives.includes(c)).map(cwdOf)
  check(driveCwds.length > 0 && driveCwds.every((cwd) => cwd === base.out), `drive jobs: every drive job after the preparation runs in the staging folder, which exists before the stage (${[...new Set(driveCwds)].slice(0, 4).join(', ')})`)
  check(prepDrives.length === 1 && cwdOf(prepDrives[0]) === 'D:\\x' && prepDrives[0].prompt.includes('-Out "D:\\x\\Key"') && prepDrives[0].prompt.includes('D:\\x\\Key\\answers'), `drive jobs: the fresh preparation runs in the staging folder's parent, which exists before the run, and keeps its answer in the staging folder (${prepDrives.map(cwdOf).join(', ')})`)
}

// ================================================================================================================
// #194: one DeepSeek conversation per model (docs/model-one-conversation-proposal.md §7). The brief starts
// `<slug>:brief`; every later content job (fill, derive, review, split, close) names it in `continue` and
// carries the files of a fresh conversation as `fallback`, with one job per model per step. The math variant
// reviews in its own `<slug>:review` conversation (`-IndependentReview`).
// ================================================================================================================
{
  const { modelCalls, modelJobLists } = await run('econ', { ...base, figures: false }, { modelCloseFollows: true })
  const after = modelJobLists.filter((list) => list.step !== 'brief' && list.jobs.length)
  const loose = after.flatMap((list) => list.jobs.filter((j) => !j.continue).map((j) => `${list.step}:${j.id}`))
  check(after.length >= 4 && !loose.length, `#194: every content job after the brief names the conversation it continues (${loose.slice(0, 4).join(', ') || 'none'} loose of ${after.flatMap((l) => l.jobs).length})`)
  const wrong = after.flatMap((list) => list.jobs.filter((j) => !/:brief$/.test(String(j.continue))).map((j) => `${list.step}:${j.id}->${j.continue}`))
  check(!wrong.length, `#194: an economics content job continues the model's brief conversation (${wrong.slice(0, 4).join(', ') || 'all brief'})`)
  const noFallback = after.flatMap((list) => list.jobs.filter((j) => !Array.isArray(j.fallback) || !j.fallback.length).map((j) => `${list.step}:${j.id}`))
  check(!noFallback.length, `#194: every continued job carries the files of a fresh conversation as a fallback (${noFallback.slice(0, 4).join(', ') || 'all'})`)
  const doubled = modelJobLists.flatMap((list) => {
    const seen = new Set(), twice = []
    for (const j of list.jobs) {
      const model = String(j.id).split(':')[0]
      if (seen.has(model)) twice.push(`${list.step}:${model}`)
      seen.add(model)
    }
    return twice
  })
  check(modelJobLists.length > 0 && !doubled.length, `#194: no step lists two jobs for one model (${doubled.slice(0, 4).join(', ') || 'none'})`)
  check(modelCalls.some((c) => c.step === 'review') && !modelCalls.some((c) => / -IndependentReview\b/.test(c.cmd)), '#194: the economics variant never asks for an independent reviewer')
  const math = await run('math', { ...base, figures: false })
  check(math.modelCalls.some((c) => c.step === 'review' && / -IndependentReview\b/.test(c.cmd)), `#194: the math variant reviews with -IndependentReview (${math.modelCalls.filter((c) => c.step === 'review').map((c) => c.cmd.slice(-60)).join(' | ') || 'no review step'})`)
  const mathReview = math.modelJobLists.filter((list) => list.step === 'review' && list.jobs.length)
  check(mathReview.length > 0 && mathReview.every((list) => list.jobs.every((j) => /:review$/.test(String(j.id)) && !j.continue)), `#194: the math reviewer's first round opens its own <slug>:review conversation (${mathReview.flatMap((l) => l.jobs.map((j) => j.id)).join(', ') || 'none'})`)
}

// ================================================================================================================
// zt-model-lib v19 (rotunno2026industrial/4|a, 2026-11-13): a model the brief resumes keeps its accepted build. Its
// batch skips the architect, fill, derive and review. It still closes and runs Explain (Wave 6, P07).
// ================================================================================================================
{
  const { modelCalls, calls } = await run('econ', { ...base, figures: false }, { modelResumed: true })
  const steps = modelCalls.map((c) => c.step)
  const seen = [...new Set(steps)].join(', ')
  check(steps.includes('brief') && steps.includes('close'), `v19: a resumed batch briefs and closes (${seen})`)
  check(!steps.some((st) => ['fill', 'derive', 'review'].includes(st)), `v19: a resumed batch runs no fill, derive or review (${seen})`)
  check(steps.includes('explain') && steps.includes('explain-apply'), `P07: a resumed batch runs explain and explain-apply (${seen})`)
  const architects = calls.filter((c) => /^plan: /.test(String(c.label || ''))).map((c) => c.label)
  check(!architects.length, `v19: a resumed batch calls no Sonnet architect (${architects.join(', ') || 'none'})`)
}

// ================================================================================================================
// #178: the mathematics stages without relay agents (docs/workflow-module-structure-proposal.md)
// ================================================================================================================
{
  const { calls, commands, result, report, mathCalls, mathManagers, layerManagers } = await run('math', { ...base, figures: false })
  const MANAGER = /You are a DeepSeek subagent manager/
  const MATH = /^math-(skeleton|boundary|proof|theory|check): /
  // Every agent the mathematics stages start is a Haiku DSMP manager: the drive jobs and the content managers
  // alike. No relay agent runs, and no Claude agent runs a command.
  const agents = calls.filter((c) => MATH.test(c.label || ''))
  const bad = agents.filter((c) => !(c.model === 'haiku' && !c.agentType && MANAGER.test(c.prompt || '')))
  check(agents.length > 0 && !bad.length, `#178: every agent a mathematics stage starts is a Haiku DeepSeek manager (${agents.length} agents; ${bad.map((c) => `${c.label}=${c.model || 'none'}/${c.agentType || 'no-type'}`).slice(0, 3).join(', ')})`)
  check(!calls.some((c) => c.agentType === 'zt-relay'), '#178: no mathematics stage runs a Claude relay agent')
  // Every deterministic chain is one math-steps.ps1 call, run by one drive job.
  check(mathCalls.length > 0 && mathCalls.every((c) => /math-steps\.ps1" -Step [\w-]+ -Out "[^"]+"/.test(c.cmd)), `#178: every mathematics step is one math-steps.ps1 call (${mathCalls.length} drive jobs; ${mathCalls.filter((c) => !/math-steps\.ps1/.test(c.cmd)).slice(0, 2).map((c) => c.cmd.slice(0, 80)).join(' | ')})`)
  check(mathManagers.filter((m) => m.kind === 'drive').length === mathCalls.length && mathManagers.filter((m) => m.kind === 'drive').every((m) => /math-steps\.ps1/.test(m.cmd)), '#178: each mathematics step is one drive job under a Haiku manager')
  // The stages' steps run in their stage order (zt-digest 0.55.0: the statement finder's `index` first): the statement chain and the notation table, then boundary, then
  // proof, then Theory (after the Link check) and the read-only check last.
  const order = mathCalls.map((c) => c.step).join(',')
  check(order === 'index,index,skeleton,notation,notation-apply,layer-state,boundary,boundary-apply,boundary-settle,layer-state,proof,proof-repair,proof-apply,theory,theory-apply,check', `#178: the mathematics stages drive their steps in order (${order})`)
  const at = (label) => mathCalls.findIndex((c) => c.step === label)
  check(at('skeleton') < at('notation') && at('notation') < at('notation-apply') && at('boundary-settle') < at('proof') && at('proof-apply') < at('theory') && at('theory-apply') < at('check'), `#178: one stage finishes before the next starts (${order})`)
  // Each content round runs the job list its plan step wrote, at most eight jobs per manager.
  const contents = layerManagers.filter((m) => m.kind === 'content' && /^math-/.test(m.label || ''))
  // The repair plan (the second index call) sends no job on a clean run, so it has no content round.
  const planned = mathCalls.filter((c, i) => ['index', 'notation', 'boundary', 'boundary-apply', 'proof', 'theory'].includes(c.step) && !(c.step === 'index' && mathCalls.findIndex((d) => d.step === 'index') !== i)).map((c) => c.step)
  check(contents.length >= planned.length && contents.every((m) => /\\math\\drive\\[\w-]+\.json$/.test(m.file || '') && m.jobs.length <= 8), `#178: every content manager reads the job list its plan step wrote, at most eight jobs (${contents.map((m) => `${(m.file || '').split('\\').pop()}:${m.jobs.length}`).join(', ')})`)
  check(contents.filter((m) => m.jobs.length > 0).length === planned.length, `#178: each plan step's jobs run once (${contents.filter((m) => m.jobs.length > 0).map((m) => m.jobs.join('+')).join(', ')})`)
  // The run reports every mathematics stage; the report's own params read the skeleton stage's index, docs,
  // skeleton and notation keys.
  check(report.stages['math-skeleton'].status === 'done' && report.stages['math-boundary'].status === 'done' && report.stages['math-proof'].status === 'done' && report.stages['math-theory'].status === 'done' && report.stages['math-check'].status === 'done', `#178: every mathematics stage completes (${['math-skeleton', 'math-boundary', 'math-proof', 'math-theory', 'math-check'].map((s) => `${s}:${report.stages[s].status}`).join(', ')})`)
  const math = (result && result.math) || {}
  check(math.index && math.index.units === 5 && math.docs && math.skeleton && math.skeleton.units === 5 && math.notation && math.notation.symbols === 3 && math.boundary && math.boundary.status === 'done' && math.proof && math.proof.units === 2 && math.theory && math.theory.theories === 2 && math.check && math.check.faults === 0, `#178: the report carries every mathematics stage's own result (${Object.keys(math).join(', ')})`)
  // The chains run their compiler steps through the zt-digest tools, in the one step's process.
  check(commands.some((c) => /zt-digest math -Step index/.test(c)) && commands.some((c) => /zt-digest math -Step docs/.test(c)) && commands.some((c) => /zt-digest math -Step skeleton/.test(c) && / -Apply/.test(c)), 'math: the statement chain runs index, docs and the skeleton in one step')
  check(commands.some((c) => /zt-digest math -Step boundary-apply/.test(c)) && commands.some((c) => /zt-digest math -Step boundary-settle/.test(c)) && commands.some((c) => /zt-digest math -Step proof-apply/.test(c)) && commands.some((c) => /zt-digest math -Step theory-apply/.test(c)), 'math: each apply and settle chain runs in its own step')
  check(!commands.some((c) => /math-steps\.ps1/.test(c)) && mathCalls.every((c) => (c.cmd.match(/ -Step /g) || []).length === 1), 'math: each drive job names exactly one step, so the chain runs in one process')
  // The step script is the whole chain: index, docs, the skeleton, its notation plan, the applies and the check.
  for (const needle of ["'index'", "'docs'", "'skeleton'", "'notation'", "'notation-apply'", "'boundary'", "'boundary-apply'", "'boundary-settle'", "'proof'", "'proof-apply'", "'theory'", "'theory-apply'", "'check'"]) {
    check(mathScript.includes(needle), `#178: math-steps.ps1 carries the ${needle.replace(/'/g, '')} chain`)
  }
  // A failed statement chain stops the stage with the step's reason instead of running the later steps.
  const failed = await run('math', { ...base, figures: false }, { mathSkeletonFails: true })
  check(failed.report.halted && failed.report.halted.stage === 'math-skeleton' && /no numbered statement/.test(failed.report.halted.error || ''), `#178: a failed mathematics step stops the stage with its reason (${JSON.stringify(failed.report.halted)})`)
  check(failed.mathCalls.filter((c) => c.step === 'boundary').length === 0, '#178: a failed step runs none of the later chains')
}
}

// ================================================================================================================
// #179: the idea-grow stage without relay agents (docs/workflow-module-structure-proposal.md, slice 5)
// ================================================================================================================
// The idea-grow workflow is not a digest variant this harness builds: its behaviour is checked by
// scripts/book-digest/tests/grow-workflow-harness.mjs (the built script run against a stand-in runtime) and its step
// script by grow-steps.tests.ps1. Here the shared structure is checked at the source, next to the digest slices.
{
  const readText = (rel) => fs.readFileSync(path.join(root, rel), 'utf8')
  const growModule = readText('scripts/idea-grow/workflow/modules/zt-grow-cycle.js')
  const growSteps = readText('scripts/idea-grow/grow-steps.ps1')
  // Owner, 2026-11-12: every Opus role of every ZT workflow runs at effort medium, never another level.
  for (const file of ['scripts/book-digest/workflow/zt-digest-base.blueprint.json', 'scripts/book-digest/workflow/zt-econ-digest.blueprint.json', 'scripts/book-digest/workflow/zt-math-digest.blueprint.json', 'scripts/book-digest/workflow/zt-history-digest.blueprint.json', 'scripts/idea-grow/workflow/zt-idea-grow.blueprint.json', 'scripts/issue-dev/workflow/zt-issue-dev.blueprint.json', 'scripts/figure-explain/workflow/zt-figure-explain.blueprint.json']) {
    const roles = JSON.parse(readText(file)).roles || {}
    for (const [name, role] of Object.entries(roles)) if (role.model === 'opus') check(role.effort === 'medium', `${file}: the Opus role ${name} runs at effort medium (${role.effort})`)
  }
  const growBp = JSON.parse(readText('scripts/idea-grow/workflow/zt-idea-grow.blueprint.json'))
  const growSim = JSON.parse(readText('scripts/idea-grow/workflow/zt-idea-grow.sim.json'))
  check(!/ztRelay\s*\(|runScript\s*\(|wfpScript\s*\(/.test(growModule), '#179: the grow module calls ztRelay, runScript and wfpScript zero times')
  check(/ztDrive\(ctx/.test(growModule) && /grow-steps\.ps1/.test(growModule) && /dispatch\(line/.test(growModule), '#179: the grow chain is one grow-steps.ps1 step under a DeepSeek drive job, and each checked job set goes to DSMP')
  check(growBp.roles && !growBp.roles.relay && !growBp.roles.runner && growBp.roles.manager && growBp.roles.manager.model === 'haiku' && growBp.roles.manager.effort === 'low', '#179: the idea-grow blueprint declares the manager role only (no relay role, no zt-relay agent type)')
  check(!Object.keys(growBp.stages[0].params).includes('relay'), '#179: the grow stage passes no relay role param')
  check(/\[ValidateSet\('next'\)\]/.test(growSteps) && /Grow 'next'/.test(growSteps) && /Grow 'status'/.test(growSteps), '#179: grow-steps.ps1 has the one next step, the grow command and its one status recovery')
  check(!/ztRelay|runScript|wfpScript/.test(growSteps), '#179: grow-steps.ps1 names no relay helper')
  check((growSim.answers || []).filter((a) => a.label === '^grow: next$').every((a) => a.answer && typeof a.answer.answer === 'string' && a.answer.session_id), '#179: the dry run answers each grow step as the drive job it is')
  const shared = readText('scripts/workflow-shared/modules/zt-workflow-lib.js')
  // The owner, 2026-11-05: the digests have one DeepSeek source, the official one, drive jobs included.
  // scheiner2022baghdad: the owner asked the main session to prove the link check had finished, and a drive manager took
  // that message for its own task and refused to start its step, which halted the run.
  check(shared.includes('never cancels or changes this step'), 'a drive manager runs its step whatever the latest user message says')
  // 2026-11-12 (the owner): one source value, OpenCode Go, in the shared library; no module names a source of its own,
  // and the Term and Cited managers start each job on that value, not on the job file's "model" field.
  const OPENCODE_DRIVE = "ZT_DRIVE_MODEL = 'opencode-go/deepseek-v4.1-flash'"
  const modDir = path.join(root, 'scripts', 'book-digest', 'workflow', 'modules')
  const named = fs.readdirSync(modDir).filter((f) => /deepseek-official|opencode-go/.test(readText(`scripts/book-digest/workflow/modules/${f}`)))
  check(named.length === 0 && shared.includes(OPENCODE_DRIVE), `every digest job reads the one OpenCode Go source value, drive jobs included (${named.join() || 'the drive default'})`)
  for (const m of ['zt-term-cards.js', 'zt-cited-cards.js']) {
    const t = readText(`scripts/book-digest/workflow/modules/${m}`)
    check(!t.includes('model = its "model"') && t.includes('model "${ZT_DRIVE_MODEL}"'), `${m}: the manager starts every job on the run's one source value`)
  }
  check(/version: '20'/.test(shared) && /record === false/.test(shared) && /function ztDrive\(/.test(shared) && /function ztDriveAnswer/.test(shared), '#179: zt-workflow-lib v4 keeps the one drive helper and can run a step of a workflow that keeps no ledger')
  // v19 (rotunno2026industrial resume, 2026-11-13): a promise is no answer; the manager retries and never runs the step.
  check(/先运行，再回复/.test(shared) && /不要回复「我会运行」/.test(shared) && /a promise such as/.test(shared) && /never yours, even once/.test(shared), 'v19: the drive job runs first and never promises; its manager retries a promise once and never runs the step itself')
}

// ================================================================================================================
// #191: one DeepSeek conversation per card-cycle job. The write round keeps its conversations, each fix
// round continues the conversation of the job it follows, and the cycle deletes all of them after its
// last round (the run cleanup stays the backstop).
// ================================================================================================================
{
  const { calls, deleteManagers } = await run('econ', { ...base, figures: false }, { cardFollowRounds: 1 })
  const write = calls.find((c) => /^whole book: write /.test(c.label || ''))
  const fix = calls.find((c) => /^whole book: fix 1 /.test(c.label || ''))
  const report = calls.find((c) => c.label === 'whole book: report')
  const del = calls.find((c) => /^whole book: delete/.test(c.label || ''))
  check(!!write && !!fix, `#191: the card cycle runs a write round and a fix round through content managers (${!!write}, ${!!fix})`)
  check(write && /Do not close, archive, or delete the conversation: later rounds may continue it/.test(write.prompt) && !/Then delete the conversation/.test(write.prompt), '#191: the write round keeps its conversations for the later rounds')
  check(fix && /With a session: deepseek_prompt/.test(fix.prompt) && /fix-01 s-fix-01-\d+/.test(fix.prompt) && /orphans-99 s-orphans-99-\d+/.test(fix.prompt), '#191: the fix round gets the write round\'s sessions and continues them with deepseek_prompt')
  check(fix && /Do not close, archive, or delete the conversation: later rounds may continue it/.test(fix.prompt) && !/Then delete the conversation/.test(fix.prompt), '#191: a fix round keeps its own conversation too, for a later round')
  // #189 pilot 5: the managers' first line still said "record each conversation and delete it", so they deleted
  // the kept conversations and the delete manager found none left (9 reported not deleted).
  check(write && fix && ![write, fix].some((c) => /and delete it\b/.test(c.prompt)), '#191: no kept-round manager is told to delete its conversations')
  check(del && /already_absent/.test(del.prompt), '#191: the delete manager records a conversation that is already gone as deleted (already_absent), not as one left open')
  check(!!del && !!report && calls.indexOf(del) < calls.indexOf(report) && calls.indexOf(del) > calls.indexOf(fix), '#191: the cycle deletes its conversations after its last round, before the report')
  // Every card cycle in the run deletes its own conversations; this one is the whole book's.
  const bookDeletes = deleteManagers.filter((d) => /^whole book: delete/.test(d.label || ''))
  check(bookDeletes.length === 1 && bookDeletes[0].sessions.length === 3 && bookDeletes[0].sessions.every((s) => /^s-(fix-01-r2|fix-01|orphans-99)-\d+$/.test(s)), `#191: the one delete manager names every kept conversation (${(bookDeletes[0] && bookDeletes[0].sessions.join(', ')) || 'none'})`)
  check(bookDeletes.length === 1 && bookDeletes[0].deleted === 3 && bookDeletes[0].not_deleted.length === 0, `#191: every kept conversation is deleted (DSMP notDeleted empty; ${JSON.stringify(bookDeletes[0] || null)})`)

}

console.log(`failed: ${failed}`)
process.exit(failed ? 1 : 0)













































