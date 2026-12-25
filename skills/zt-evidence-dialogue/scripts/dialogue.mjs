// The evidence dialogue of one empirical model (docs/empirical-models-proposal.md §9.5): the conversation of §7
// between its estimates and the rest of the box, found by script, judged by DeepSeek, written by script.
//   node dialogue.mjs survey <head> [--out <dir>]   the candidate pairs and the judge's message files
//   node dialogue.mjs survey (--heads <h1,h2,...> | --book <key>) [--out <root>] [--json]
//   node dialogue.mjs apply  <head> --answers <file> [--out <dir>]   writes the judged Links (agent Cards only)
//   node dialogue.mjs check  <head> [--out <dir>]   every written Link resolves; a second survey proposes nothing
//   node dialogue.mjs check  --heads <h1,h2,...> --out <root> [--json]
// A candidate pair is one estimate of this model and one Card elsewhere that may state the same estimand: an
// estimate part of another empirical model, or a Finding Card of another book, whose text shares a Term with this
// model's estimand (a Term link `[[label@address]]`, or a Term the zt-term-sync pass linked to it). A pair that
// has an ordinary citation or all required correspondence links is already covered.
import crypto from 'node:crypto'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import * as zt from './zt.mjs'

/** The Term addresses a text links (`[[label@address]]`). */
export function termTargets(text) {
  return [...String(text || '').matchAll(/\[\[[^\]@]*@([^\]]+)\]\]/g)].map((m) => m[1].trim())
}

/** The plain Link targets of a text (`[[address]]`, Term links excluded). */
export function linkTargets(text) {
  return [...String(text || '').matchAll(/\[\[([^\]@]+)\]\]/g)].map((m) => m[1].trim())
}

/**
 * One section of a body (`**估计对象**`), up to the next bold label or the source line. The label may also stand
 * inline at a line start (`问题：…`, `**问题**：…`, as bergin2026exchange/6|a writes it): the text after its colon
 * opens the section.
 */
export function section(body, name) {
  const lines = String(body || '').split('\n')
  const inline = new RegExp(`^\\s*(?:\\*\\*${name}\\*\\*|${name})\\s*[：:]\\s*(.*)$`)
  const at = lines.findIndex((l) => l.trim().replace(/[：:]$/, '') === `**${name}**` || inline.test(l))
  if (at < 0) return ''
  const out = []
  const first = (lines[at].match(inline) || [])[1]?.trim()
  if (first) out.push(first)
  for (const l of lines.slice(at + 1)) {
    if (/^\s*\*\*[^*]+\*\*\s*[：:]?\s*$/.test(l) || /^\s*来源[：:]/.test(l)) break
    out.push(l)
  }
  return out.join('\n').trim()
}

/** The Terms of a set of texts, widened by the equivalences zt-term-sync wrote (a Term Card's Links to Term Cards). */
export function widen(terms, equivalents) {
  const out = new Set(terms)
  for (const t of terms) for (const e of equivalents.get(t) || []) out.add(e)
  return out
}

/**
 * The Terms of the model's estimand: the Terms the head links in its title, **问题** and **估计对象**. A Term is
 * linked only where a Card first names it (ebrill2001modern/5|a links 增值税 in **问题**, and **估计对象** names it as
 * plain text), so **估计对象** alone often holds none. A Term of a later section (a regressor) is not the estimand.
 */
export function headTerms(head) {
  const body = head.body || ''
  const text = [head.title || '', section(body, '问题'), section(body, '估计对象')].join('\n')
  return [...new Set(termTargets(text))]
}

/**
 * The Terms one estimate of ours pairs on: the Terms of what it measures (its own text's Terms, widened, without the
 * head's Terms that every estimate of the model shares), `specific`; an estimate that names no Term of its own pairs
 * on the head's Terms. `widened`: the estimate's own Terms with their zt-term-sync equivalents (default: its links).
 */
export function estimateTerms(text, head, widened = new Set(termTargets(text)), frame = new Set()) {
  const own = new Set([...widened].filter((t) => !head.has(t) && !frame.has(t)))
  return own.size ? { terms: own, specific: true } : { terms: new Set(head), specific: false }
}

/**
 * The reporting frame of one model: the Terms that at least half of its estimates link (标准误, 设定, 点估计), when it
 * has three estimates or more. Such a Term tells no estimate apart from its siblings, so it says nothing of what one
 * estimate measures and forms no pair (dell2010persistent: 1,105 pairs among its own models, nearly all on 标准误).
 * `termLists`: one list of Term addresses per estimate.
 */
export function frameTerms(termLists) {
  const n = termLists.length
  const count = new Map()
  for (const list of termLists) for (const t of new Set(list)) count.set(t, (count.get(t) || 0) + 1)
  return new Set(n >= 3 ? [...count].filter(([, k]) => 2 * k >= n).map(([t]) => t) : [])
}

const isModelHead = (row) => row.type === 'model' && !row.head
const isEmpiricalHead = (row) => isModelHead(row) && row.level === 'empirical'

/**
 * The other side of the dialogue, read from every Literature tree (`get_tree` replies): the heads of the other
 * empirical models, and the Finding Cards of the other books. search_cards stops at 200 rows and has no paging.
 */
export function otherSide(trees, head) {
  const key = head.split('/')[0]
  const rows = trees.flatMap((t) => t.cards || [])
  return {
    heads: rows.filter((r) => isEmpiricalHead(r) && r.address !== head).map((r) => r.address),
    findings: rows.filter((r) => r.type === 'finding' && !r.address.startsWith(key + '/')).map((r) => r.address),
  }
}

/**
 * The keys of judged pairs, in both directions (an A-B verdict also answers B-A): by statement key when the
 * record has it (so a move that renames Cards or rewrites Links does not re-judge, while editing a Card's
 * statement at a reused address DOES reopen judgment instead of being masked by bare `from>to`), else by
 * statement fingerprint, else by bare address for legacy records written before fingerprints existed.
 */
export function judgedKeys(records) {
  const keys = new Set()
  for (const r of records) {
    if (r.from_sk && r.to_sk) {
      keys.add(`$${r.from_sk}>${r.to_sk}`); keys.add(`$${r.to_sk}>${r.from_sk}`)
    } else if (r.from_fp && r.to_fp) {
      keys.add(`#${r.from_fp}>${r.to_fp}`); keys.add(`#${r.to_fp}>${r.from_fp}`)
    } else {
      keys.add(`${r.from}>${r.to}`); keys.add(`${r.to}>${r.from}`)
    }
  }
  return keys
}

/**
 * The statement key of one body: the statement with every Link kept in place but without its address, a Term link
 * read as its label, the reverse-link block, the generated `**对应**` correspondence block, and the source lines
 * dropped. Excluding `**对应**` ensures that writing a correspondence link to card C never invalidates previously
 * judged negative pairs (A, B) whose substantive estimate did not change (Astra #17).
 */
export function statementKey(body) {
  const lines = String(body || '').replace(/\r\n?/g, '\n').split('<!-- zt:reverse-links -->')[0].split('\n')
  const { at, end } = correspondenceSection(lines)
  if (at >= 0) lines.splice(at, end - at)
  const text = lines.filter((l) => !/^\s*(来源|出处|Source)\s*[：:]/.test(l)).join('\n')
    .replace(/\[\[([^\]@]*)@[^\]]*\]\]/g, '$1')
    .replace(/\[\[[^\]]*\]\]/g, '[[]]')
    .trim()
  return crypto.createHash('sha256').update(text).digest('hex')
}

/**
 * Extracts explicit `zt-term-sync` equivalent Term addresses from a Term Card's `等义术语：` line
 * (matching `tools/zt-digest/src/term_sync.rs::LINK_LABEL`). Ordinary cross-book citations elsewhere in
 * the body are ignored so `synced_terms / total_terms` and candidate widening stay accurate (Astra #18).
 */
export function termSyncEquivs(body) {
  const lines = String(body || '').replace(/\r\n?/g, '\n').split('\n')
  const line = lines.find((l) => l.trim().startsWith('等义术语：') || l.trim().startsWith('等义术语:'))
  if (!line) return []
  return linkTargets(line)
}

/** Deterministic survey content digest so stale answer files from earlier surveys cannot be misapplied (Astra #15). */
export function surveyId(head, pairs) {
  const canon = JSON.stringify({
    head,
    pairs: pairs.map((p) => [p.id, p.from, p.to, p.from_sk || '', p.to_sk || '']),
  })
  return crypto.createHash('sha256').update(canon).digest('hex').slice(0, 16)
}

/** The pairs no earlier judgment answered, by address or by statements, numbered again. */
export function unjudged(pairs, keys) {
  const known = (p) => keys.has(`${p.from}>${p.to}`) || (p.from_fp && p.to_fp && keys.has(`#${p.from_fp}>${p.to_fp}`))
    || (p.from_sk && p.to_sk && keys.has(`$${p.from_sk}>${p.to_sk}`))
  return pairs.filter((p) => !known(p)).map((p, k) => ({ ...p, id: `p${k + 1}` }))
}

/**
 * The judged record of one box: a JSON-lines file under the home folder, one per zt config folder (the test box
 * and the live box never share one).
 */
export function judgedFile(env = process.env, home = os.homedir()) {
  const box = env.ZT_CONFIG_DIR ? String(env.ZT_CONFIG_DIR).replace(/[^A-Za-z0-9]+/g, '-').replace(/^-|-$/g, '') : 'default'
  return path.join(home, '.zt-evidence-dialogue', `judged-${box}.jsonl`)
}

function readJudged(file = judgedFile()) {
  if (!fs.existsSync(file)) return []
  return fs.readFileSync(file, 'utf8').split(/\r?\n/).filter((l) => l.startsWith('{')).map((l) => JSON.parse(l))
}

/**
 * Counts how many inspected Term Cards have at least one cross-book equivalent Link from `zt-term-sync`.
 * Used by survey() to report `synced_terms / total_terms` (S6 visibility without coupling term-sync).
 */
export function termSyncStats(equivalents) {
  let total_terms = 0
  let synced_terms = 0
  for (const [term, targets] of equivalents.entries()) {
    total_terms++
    const book = String(term).split('/')[0]
    if ((targets || []).some((addr) => String(addr).split('/')[0] !== book)) synced_terms++
  }
  return { total_terms, synced_terms }
}

/**
 * The candidate pairs without an ordinary citation or complete correspondence. `ours`: [{address, body, terms, specific}] (estimateTerms),
 * `theirs`: [{address, body, kind, own, head}]: `own` the Terms of their Card's text, `head` its model head's Terms
 * (empty for a Finding Card). A specific estimate pairs with a Card whose own text shares one of its Terms; an
 * estimate without Terms of its own pairs with a Card in another book that shares a head Term in its text or its
 * head (within-book head-term-only fallback pairs are suppressed to avoid N×M book-wide topic noise, O4).
 */
export function pairsFor(ours, theirs) {
  const pairs = []
  const sources = ours.map((o) => [o, o.authoredLinks ?? authoredLinkTargets(o.body)])
  for (const t of theirs) {
    const tBook = String(t.address || '').split('/')[0]
    const own = t.frame ? new Set([...t.own].filter((x) => !t.frame.has(x))) : t.own
    const target = t.authoredLinks ?? authoredLinkTargets(t.body)
    for (const [o, source] of sources) {
      const sameBook = String(o.address || '').split('/')[0] === tBook
      if (sameBook && !o.specific) continue
      const pool = o.specific ? own : new Set([...own, ...t.head])
      const shared = [...pool].filter((x) => o.terms.has(x))
      if (!shared.length) continue
      if (source.ordinary.has(t.address) || target.ordinary.has(o.address)) continue
      const forward = source.correspondence.has(t.address)
      const back = target.correspondence.has(o.address)
      const bidirectional = t.kind === 'estimate' && o.workspace === 'agent' && t.workspace === 'agent'
      if (bidirectional ? forward && back : forward || back) continue
      pairs.push({
        id: `p${pairs.length + 1}`, from: o.address, to: t.address,
        from_fp: o.statement_fingerprint, to_fp: t.statement_fingerprint,
        from_sk: statementKey(o.body), to_sk: statementKey(t.body), kind: t.kind, shared,
        ...(t.workspace ? { to_workspace: t.workspace } : {}),
      })
    }
  }
  return pairs
}

/** The judge's messages: twelve pairs a message, each with both texts. */
export function messages(pairs, text) {
  const out = []
  for (let i = 0; i < pairs.length; i += 12) {
    const chunk = pairs.slice(i, i + 12)
    out.push(chunk.map((p) => `## ${p.id}\n\n### 本模型的估计 [[${p.from}]]\n\n${text(p.from)}\n\n### 另一张卡（${p.kind === 'finding' ? 'Finding Card' : '估计'}）[[${p.to}]]\n\n${text(p.to)}\n\n共同的术语：${p.shared.join('、')}`).join('\n\n'))
  }
  return out
}

const CORRESPONDENCE = /^\s*(?:\*\*对应\*\*(?:\s*[：:]\s*(.*))?|对应\s*[：:]\s*(.*))\s*$/
const CARD_END = /^\s*(?:(?:来源|出处|Source)\s*[：:]|<!-- zt:reverse-links -->)/
const SECTION_END = /^\s*(?:\*\*[^*]+\*\*(?:\s*[：:].*|\s*)$|#{1,6}\s)/

function correspondenceSection(lines) {
  const boundary = lines.findIndex((l) => CARD_END.test(l))
  const limit = boundary < 0 ? lines.length : boundary
  for (let at = 0; at < limit; at++) {
    const match = CORRESPONDENCE.exec(lines[at])
    if (!match) continue
    let end = at + 1
    while (end < limit && !SECTION_END.test(lines[end])) end++
    return { at, end, inline: match[1] ?? match[2] ?? '', limit }
  }
  return { at: -1, end: limit, inline: '', limit }
}

function sectionTargets(lines, section) {
  const { at, end, inline } = section
  return new Set(at < 0 ? [] : linkTargets([inline, ...lines.slice(at + 1, end)].join('\n')))
}

const CORRESPONDENCE_RELATION = /^\s*(?:[-*+]\s+)?(印证|反驳|对照)\s*\[\[([^\]@]+)\]\]/

function correspondenceKinds(body, target) {
  const lines = String(body || '').split('\n')
  const { at, end, inline } = correspondenceSection(lines)
  const kinds = new Set()
  if (at < 0) return kinds
  for (const line of [inline, ...lines.slice(at + 1, end)]) {
    const match = CORRESPONDENCE_RELATION.exec(line)
    if (match && match[2].trim() === target) kinds.add(match[1])
  }
  return kinds
}

function authoredLinkTargets(body) {
  const lines = String(body || '').split('<!-- zt:reverse-links -->')[0].split('\n')
  const section = correspondenceSection(lines)
  const correspondence = sectionTargets(lines, section)
  if (section.at >= 0) lines.splice(section.at, section.end - section.at)
  return { ordinary: new Set(linkTargets(lines.join('\n'))), correspondence }
}

/** A body with one more line in its `**对应**` section (made when missing); none when the Link is there already. */
export function withCorrespondence(body, target, line) {
  const lines = String(body || '').split('\n')
  const section = correspondenceSection(lines)
  const { at, limit } = section
  if (at >= 0) {
    if (sectionTargets(lines, section).has(target)) return null
    let { end } = section
    while (end > at + 1 && !lines[end - 1].trim()) end--
    lines.splice(end, 0, line)
    return lines.join('\n')
  }
  const block = ['**对应**', line, '']
  if (limit < lines.length) lines.splice(limit, 0, ...block)
  else lines.push('', ...block.slice(0, 2))
  return lines.join('\n')
}

const KINDS = new Set(['对照', '印证', '反驳'])

/** The Links an answer file asks for: one per judged pair of the same estimand with a kind word. */
export function linksFromAnswers(pairs, answers) {
  const byId = new Map(pairs.map((p) => [p.id, p]))
  const out = []
  for (const a of answers) {
    const p = byId.get(a.pair)
    // A not-comparable pair of the same estimand is written with 对照 (judge.zh.md); same: false never is.
    if (!p || a.same !== true || !KINDS.has(a.kind)) continue
    const reason = String(a.reason || '').replace(/[。\s]+$/, '')
    out.push({ pair: p.id, from: p.from, to: p.to, line: `${a.kind} [[${p.to}]]：${reason}。`, back: p.kind === 'estimate' ? `${a.kind} [[${p.from}]]：${reason}。` : null })
  }
  return out
}

// --- the box ---------------------------------------------------------------------------------------------------

const bookOf = (at) => at.split('/')[0]
const estimateAddresses = (m) => (m.build.order || [])
  .filter((o) => ['estimate', 'parameter'].includes(o.role) && o.line !== 'shared').map((o) => o.address)

const isTitleModelHead = (row) => row.type === 'model' && !row.facet

function literatureRows(reads, book) {
  let reply
  try {
    [reply] = reads([{ tool: 'export_titles', arguments: { zone: 'literature' } }])
  } catch (error) {
    if (error.code === 'revision_drift') throw error
    // An unavailable or oversized title export still has the per-tree read path.
    return legacyLiteratureRows(reads, book)
  }
  if (reply?.complete !== true || !Array.isArray(reply.titles) || reply.count !== reply.titles.length) {
    throw new Error('export_titles returned an incomplete Literature title list')
  }
  if (reply.titles.some((row) => row.type === 'model' && !Object.hasOwn(row, 'level'))) {
    return legacyLiteratureRows(reads, book)
  }
  const treesByKey = new Map()
  for (const row of reply.titles) {
    if (!treesByKey.has(row.tree)) treesByKey.set(row.tree, [])
    treesByKey.get(row.tree).push(row)
  }
  return { treesByKey, modelHead: isTitleModelHead }
}

function legacyLiteratureRows(reads, book) {
  const [{ trees }] = reads([{ tool: 'list_trees', arguments: {} }])
  const literature = trees.filter((t) => t.kind === 'literature')
  if (book && !literature.some((t) => t.tree === book)) throw new Error(`${book} is not a Literature tree`)
  const views = reads(literature.map(({ tree }) => ({ tool: 'get_tree', arguments: { tree } })))
  for (const [i, view] of views.entries()) {
    if (view.complete !== true || view.tree !== literature[i].tree || !Array.isArray(view.cards)) {
      throw new Error(`get_tree returned an incomplete view of ${literature[i].tree}`)
    }
  }
  return { treesByKey: new Map(views.map(({ tree, cards }) => [tree, cards])), modelHead: isModelHead }
}

function surveyCorpus({ heads = [], book }, { reads, cards, treeModels }) {
  const { treesByKey, modelHead } = literatureRows(reads, book)
  if (book && !treesByKey.has(book)) throw new Error(`${book} is not a Literature tree`)
  const empiricalByTree = new Map()
  const candidateHeads = []
  const findings = []
  for (const [tree, rows] of treesByKey) {
    const empirical = []
    for (const row of rows) {
      if (modelHead(row) && row.level === 'empirical') empirical.push(row.address)
      if (row.type === 'finding') findings.push(row.address)
    }
    empiricalByTree.set(tree, empirical)
    candidateHeads.push(...empirical)
  }
  const candidateSet = new Set(candidateHeads)
  const selectedOnly = new Map()
  for (const head of heads) {
    if (candidateSet.has(head)) continue
    const tree = bookOf(head)
    if (!selectedOnly.has(tree)) selectedOnly.set(tree, [])
    selectedOnly.get(tree).push(head)
  }
  const requests = []
  for (const [tree, rows] of treesByKey) {
    if (tree === book) {
      requests.push({ tree, allHeads: rows.filter(modelHead).map((r) => r.address) })
    } else {
      const targets = [...empiricalByTree.get(tree), ...(selectedOnly.get(tree) || [])]
      if (targets.length) requests.push({ tree, heads: targets })
    }
    selectedOnly.delete(tree)
  }
  for (const [tree, targets] of selectedOnly) requests.push({ tree, heads: targets })
  const models = treeModels(requests)
  const modelByHead = new Map(models.map((m) => [m.head.address, m]))
  const selection = book ? models.filter((m) => m.level === 'empirical' && bookOf(m.head.address) === book)
    .map((m) => m.head.address) : heads
  for (const at of selection) {
    const m = modelByHead.get(at)
    if (m?.level !== 'empirical') throw new Error(`${at} is not an empirical model (level ${m?.level})`)
  }
  const specs = new Map([...new Set([...candidateHeads, ...selection])].map((at) => {
    const m = modelByHead.get(at)
    if (m?.level !== 'empirical') throw new Error(`get_tree_models did not return empirical model ${at}`)
    return [at, { head: new Set(headTerms(m.head)), addresses: estimateAddresses(m) }]
  }))
  const findingAddresses = findings.filter((at) => selection.some((head) => bookOf(head) !== bookOf(at)))
  const addresses = [...new Set([...Array.from(specs.values()).flatMap((s) => s.addresses), ...findingAddresses])]
  const byAddress = new Map()
  const keep = (requested, rows) => rows.forEach((c, i) => byAddress.set(requested[i], c))
  keep(addresses, cards(addresses))
  const evidence = new Map()
  for (const [at, c] of byAddress) {
    if (!c) throw new Error(`survey Card missing at ${at}`)
    evidence.set(at, { ...c, own: new Set(termTargets(`${c.title}\n${c.body}`)), authoredLinks: authoredLinkTargets(c.body) })
  }
  for (const spec of specs.values()) {
    const estimates = spec.addresses.map((at) => evidence.get(at))
    const frame = frameTerms(estimates.map((c) => c.own))
    spec.estimates = estimates.map((c) => ({
      ...c, kind: 'estimate', frame, head: spec.head,
      specificTerms: [...c.own].filter((t) => !frame.has(t)),
    }))
  }
  const termsByHead = new Map(selection.map((head) => {
    const spec = specs.get(head)
    return [head, new Set([...spec.head, ...spec.estimates.flatMap((c) => c.specificTerms)])]
  }))
  const unreadTerms = [...new Set(Array.from(termsByHead.values()).flatMap((terms) => [...terms]))]
    .filter((at) => !byAddress.has(at))
  keep(unreadTerms, cards(unreadTerms))
  const equivalents = new Map()
  for (const terms of termsByHead.values()) for (const at of terms) {
    if (equivalents.has(at)) continue
    const c = byAddress.get(at)
    equivalents.set(at, c ? termSyncEquivs(c.body).filter((target) => c.links.includes(target)) : [])
  }
  return {
    selection, specs, candidateHeads, termsByHead, equivalents,
    findings: findingAddresses.map((at) => ({ ...evidence.get(at), kind: 'finding', head: new Set() })),
    text: new Map([...evidence.values()].map((c) => [c.address, `${c.title}\n\n${c.body}`])),
  }
}

function writeSurvey(head, out, corpus, judged) {
  const spec = corpus.specs.get(head)
  const estimandTerms = widen(spec.head, corpus.equivalents)
  const ours = spec.estimates.map((c) => ({
    ...c, ...estimateTerms('', estimandTerms, widen(c.specificTerms, corpus.equivalents), c.frame),
  }))
  const theirs = [
    ...corpus.candidateHeads.filter((at) => at !== head).flatMap((at) => corpus.specs.get(at).estimates),
    ...corpus.findings.filter((c) => bookOf(c.address) !== bookOf(head)),
  ]
  const pairs = unjudged(pairsFor(ours, theirs), judged)
  const equivalents = new Map([...corpus.termsByHead.get(head)].map((t) => [t, corpus.equivalents.get(t)]))
  const { total_terms, synced_terms } = termSyncStats(equivalents)
  const sid = surveyId(head, pairs)
  fs.mkdirSync(out, { recursive: true })
  // Remove stale answer/audit/applied files from an earlier survey so reused p1..pN IDs or old apply results can never be misread.
  for (const f of fs.readdirSync(out)) {
    if (/^(?:answers(?:-\d+)?\.jsonl|audit_same_true\.json|applied\.json)$/.test(f)) fs.rmSync(path.join(out, f))
  }
  fs.writeFileSync(path.join(out, 'pairs.json'), JSON.stringify({ head, survey_id: sid, estimand_terms: [...estimandTerms], synced_terms, total_terms, pairs }, null, 2))
  const files = writeMessages(out, head, messages(pairs, (at) => corpus.text.get(at)))
  return { head, survey_id: sid, ours: ours.length, theirs: theirs.length, pairs: pairs.length, synced_terms, total_terms, messages: files }
}

const defaultOut = (head) => path.join(os.tmpdir(), 'zt-evidence-dialogue', head.replace(/[^A-Za-z0-9]+/g, '-'))
const swarmSlug = (head) => head.replaceAll('/', '__').replace(/[^A-Za-z0-9_]+/g, '_').replace(/^_+|_+$/g, '')

export function surveyBatch(selection, root, { client = zt, judgedPath = judgedFile() } = {}) {
  const corpus = client.withRevision((view) => surveyCorpus(selection, view))
  const judged = judgedKeys(readJudged(judgedPath))
  const outputs = corpus.selection.map((head) => root ? path.join(root, swarmSlug(head)) : defaultOut(head))
  if (new Set(outputs.map((out) => out.toLowerCase())).size !== outputs.length) throw new Error('survey output paths collide')
  return { surveys: corpus.selection.map((head, i) => ({
    ...writeSurvey(head, outputs[i], corpus, judged), out: outputs[i], pairs_file: path.join(outputs[i], 'pairs.json'),
  })) }
}

export function survey(head, out, { client = zt, judgedPath = judgedFile() } = {}) {
  const corpus = client.withRevision((view) => surveyCorpus({ heads: [head] }, view))
  return writeSurvey(head, out, corpus, judgedKeys(readJudged(judgedPath)))
}

/** Writes the judge's message files, after removing the ones an earlier survey left in `out`. */
export function writeMessages(out, head, bodies) {
  fs.mkdirSync(out, { recursive: true })
  for (const f of fs.readdirSync(out)) if (/^judge-\d+\.md$/.test(f)) fs.rmSync(path.join(out, f))
  return bodies.map((body, k) => {
    const file = path.join(out, `judge-${k + 1}.md`)
    fs.writeFileSync(file, `# 证据对话：[[${head}]] 第 ${k + 1} 组\n\n${body}\n`)
    return file
  })
}

/** The links an apply wrote; a model whose survey found no pair has no apply, and no links. */
export function readApplied(out) {
  const file = path.join(out, 'applied.json')
  return fs.existsSync(file) ? JSON.parse(fs.readFileSync(file, 'utf8')) : { links: [] }
}

const carriers = (l) => [[l.from, l.to, l.line], ...(l.back ? [[l.to, l.from, l.back]] : [])]

function readEndpoints(links, client, consistent = true) {
  const addresses = [...new Set(links.flatMap((l) => [l.from, l.to]))]
  if (!addresses.length) return new Map()
  const cards = consistent ? client.withRevision((view) => view.cards(addresses)) : client.cards(addresses)
  return new Map(addresses.map((at, i) => [at, cards[i]]))
}

function changedEndpoint(pair, cards) {
  if (typeof pair.to_workspace === 'string' && cards.get(pair.to)?.workspace !== pair.to_workspace) return pair.to
  for (const [at, key] of [[pair.from, pair.from_sk], [pair.to, pair.to_sk]]) {
    const card = cards.get(at)
    if (typeof card?.body !== 'string' || statementKey(card.body) !== key) return at
  }
}

const changedStatement = (at) => `statement at ${at} changed or is missing; run a new survey`

function applyRefusal(links, byId, cards) {
  for (const link of links) {
    const changed = changedEndpoint(byId.get(link.pair), cards)
    if (changed) return { at: changed, ok: false, error: { code: 'stale_statement', message: changedStatement(changed) } }
    for (const [at, target, line] of carriers(link)) {
      const [, kind] = CORRESPONDENCE_RELATION.exec(line)
      for (const existing of correspondenceKinds(cards.get(at)?.body, target)) {
        if (existing === kind) continue
        return { at, ok: false, error: {
          code: 'conflicting_correspondence',
          message: `${at} already has ${existing} to ${target}; cannot apply ${kind}`,
        } }
      }
    }
  }
}

export function apply(head, out, answersFile, { client = zt, judgedPath = judgedFile() } = {}) {
  const { pairs } = JSON.parse(fs.readFileSync(path.join(out, 'pairs.json'), 'utf8'))
  const byId = new Map(pairs.map((p) => [p.id, p]))
  const answers = fs.readFileSync(answersFile, 'utf8').split(/\r?\n/).map((l) => l.trim()).filter((l) => l.startsWith('{')).map((l) => JSON.parse(l))
  const links = linksFromAnswers(pairs, answers)
  const additions = new Map()
  for (const l of links) for (const [at, target, line] of carriers(l)) {
    if (!additions.has(at)) additions.set(at, [])
    additions.get(at).push([target, line, l])
  }
  const observed = new Map()
  const written = []
  const failures = []
  try {
    const refusal = applyRefusal(links, byId, readEndpoints(links, client))
    if (refusal) failures.push(refusal)
  } catch (error) {
    failures.push({ ok: false, error: error.details || { message: error.message } })
  }
  // Refresh each carrier's raw base and its paired statements after earlier writes.
  for (const [at, lines] of additions) {
    if (failures.length) break
    try {
      const scoped = lines.map(([, , link]) => link)
      const current = readEndpoints(scoped, client, false)
      const refusal = applyRefusal(scoped, byId, current)
      if (refusal) {
        failures.push(refusal)
        break
      }
      const card = current.get(at)
      observed.set(at, card)
      if (card?.workspace === 'human') continue
      if (card?.workspace !== 'agent' || card.address !== at || typeof card.text !== 'string'
          || !card.text || typeof card.body !== 'string' || card.term_links === 'label') {
        failures.push({ at, ok: false, error: { code: 'missing_base', message: `no raw Card text for ${at}` } })
        break
      }
      let body = card.body
      for (const [target, line] of lines) body = withCorrespondence(body, target, line) ?? body
      if (body === card.body) continue
      const [result] = client.writes([{ tool: 'edit_card', arguments: { at, body, base: card.text } }], [at])
      if (!result.ok) {
        failures.push(result)
        break
      }
      written.push(at)
    } catch (error) {
      failures.push({ at, ok: false, error: error.details || { message: error.message } })
      break
    }
  }
  const failedAt = new Set(failures.map((r) => r.at).filter(Boolean))
  let reread = new Map()
  let verification_error
  try { reread = readEndpoints(links, client) }
  catch (error) { verification_error = error.message }
  const verified = new Set()
  const unverified = new Set()
  for (const l of links) {
    const changed = changedEndpoint(byId.get(l.pair), reread)
    if (changed) verification_error ??= changedStatement(changed)
    const expected = carriers(l)
    // A positive verdict needs at least one agent carrier and every required direction persisted.
    const complete = !changed
      && expected.some(([at]) => observed.get(at)?.workspace === 'agent')
      && expected.every(([at, target, line]) => {
        const before = observed.get(at)
        const after = reread.get(at)
        if (!before || !after || failedAt.has(at) || before.card_id !== after.card_id
            || before.workspace !== after.workspace) return false
        if (after.workspace === 'human') return true
        const [, kind] = CORRESPONDENCE_RELATION.exec(line)
        const kinds = correspondenceKinds(after.body, target)
        return kinds.size === 1 && kinds.has(kind)
      })
    if (complete) verified.add(l.pair)
    else unverified.add(l.pair)
  }
  const judged = answers
    .filter((a) => byId.has(a.pair))
    .filter((a) => a.same !== true || (KINDS.has(a.kind) && verified.has(a.pair) && !unverified.has(a.pair)))
    .map((a) => ({ from: byId.get(a.pair).from, to: byId.get(a.pair).to, from_fp: byId.get(a.pair).from_fp, to_fp: byId.get(a.pair).to_fp, from_sk: byId.get(a.pair).from_sk, to_sk: byId.get(a.pair).to_sk, same: a.same, kind: a.kind, verdict: a.verdict, head, at: new Date().toISOString() }))
  if (judged.length) {
    fs.mkdirSync(path.dirname(judgedPath), { recursive: true })
    fs.appendFileSync(judgedPath, judged.map((j) => `${JSON.stringify(j)}\n`).join(''))
  }
  fs.writeFileSync(path.join(out, 'applied.json'), JSON.stringify({ head, links, written, errors: failures, unverified: [...unverified], verification_error }, null, 2))
  const errors = failures.length || unverified.size
  const error = failures[0]?.error.error
  return { head, links: links.length, written: written.length, errors, ok: errors === 0,
    failedAt: [...failedAt], unverified: [...unverified], failures, verification_error, ...(error && { error }) }
}

function prepareCheck({ head, out, allowEmptySurvey }, judged) {
  const pairsFile = path.join(out, 'pairs.json')
  const appliedFile = path.join(out, 'applied.json')
  try {
    const allowNoApply = allowEmptySurvey && !fs.existsSync(appliedFile)
    const pairs = allowNoApply && !fs.existsSync(pairsFile)
      ? [] : JSON.parse(fs.readFileSync(pairsFile, 'utf8'))?.pairs
    if (!Array.isArray(pairs)) throw new Error('invalid pairs.json')
    if (allowNoApply && pairs.length === 0) return { head, out, pairs, applied: { links: [] } }

    const applied = JSON.parse(fs.readFileSync(appliedFile, 'utf8'))
    if (!applied || typeof applied !== 'object' || applied.head !== head
        || !Array.isArray(applied.errors) || applied.errors.length !== 0
        || !Array.isArray(applied.unverified) || applied.unverified.length !== 0
        || applied.verification_error || !Array.isArray(applied.links) || !Array.isArray(applied.written)) {
      throw new Error('invalid or unsuccessful applied.json')
    }
    if (applied.links.length === 0) {
      if (applied.written.length > 0) throw new Error('invalid applied.json: written cards without links')
      const missingJudgments = unjudged(pairs, judged).length
      return { result: { head, broken: 0, missing_links: 0, proposed_again: 0, unjudged: missingJudgments, ok: missingJudgments === 0 } }
    }
    return { head, out, pairs, applied }
  } catch (error) {
    return { result: { head, ok: false, error: error.message } }
  }
}

function checkLinks({ head, out, pairs, applied }, cards, corpus, judged) {
  let broken = 0
  let missing_links = 0
  for (const l of applied.links) {
    if (!cards.get(l.from)) broken++
    if (!cards.get(l.to)) broken++
    for (const [at, target, line] of carriers(l)) {
      const card = cards.get(at)
      if (card?.workspace !== 'agent') continue
      const expectedKind = CORRESPONDENCE_RELATION.exec(line)?.[1]
      const kinds = correspondenceKinds(card.body, target)
      if (kinds.size !== 1 || !kinds.has(expectedKind)) missing_links++
    }
  }
  const second = path.join(out, 'second')
  writeSurvey(head, second, corpus, judged)
  const appliedPairs = new Set(applied.links.map((l) => `${l.from}>${l.to}`))
  const proposed_again = JSON.parse(fs.readFileSync(path.join(second, 'pairs.json'), 'utf8')).pairs
    .filter((p) => appliedPairs.has(`${p.from}>${p.to}`)).length
  const missingJudgments = unjudged(pairs, judged).length
  return { head, broken, missing_links, proposed_again, unjudged: missingJudgments,
    ok: broken === 0 && missing_links === 0 && proposed_again === 0 && missingJudgments === 0 }
}

function checkOutputs(targets, { client = zt, judgedPath = judgedFile() } = {}) {
  const judged = judgedKeys(readJudged(judgedPath))
  const prepared = targets.map((target) => prepareCheck(target, judged))
  const positive = prepared.filter((entry) => !entry.result)
  if (!positive.length) return prepared.map((entry) => entry.result)

  const links = positive.flatMap((entry) => entry.applied.links)
  const heads = positive.map((entry) => entry.head)
  const { cards, corpus } = client.withRevision((view) => ({
    cards: readEndpoints(links, view, false),
    corpus: surveyCorpus({ heads }, view),
  }))
  return prepared.map((entry) => entry.result ?? checkLinks(entry, cards, corpus, judged))
}

export function check(head, out, options = {}) {
  return checkOutputs([{ head, out, allowEmptySurvey: true }], options)[0]
}

export function checkBatch(heads, root, { client = zt, judgedPath = judgedFile() } = {}) {
  const targets = heads.map((head) => ({ head, out: path.join(root, swarmSlug(head)) }))
  if (new Set(targets.map(({ out }) => out.toLowerCase())).size !== targets.length) throw new Error('check output paths collide')
  const checks = checkOutputs(targets, { client, judgedPath })
  return { checks, ok: checks.every((entry) => entry.ok === true) }
}

export function runDialogue([verb, ...args], options = {}) {
  const usage = () => Object.assign(new Error('usage: node dialogue.mjs survey|apply|check <head> [--out <dir>] [--answers <file>] or survey (--heads <h1,h2,...> | --book <key>) [--out <root>] [--json] or check --heads <h1,h2,...> --out <root> [--json]'), { exitCode: 2 })
  const opt = (name) => {
    const i = args.indexOf(name)
    if (i < 0) return null
    const value = args[i + 1]
    if (!value || value.startsWith('--')) throw usage()
    return value
  }
  const head = args[0]?.startsWith('--') ? null : args[0]
  const batch = args.includes('--heads') || args.includes('--book')
  const heads = [...new Set((opt('--heads') || '').split(',').map((at) => at.trim()).filter(Boolean))]
  const book = opt('--book')
  const out = opt('--out')
  const validHeads = heads.length && heads.every((at) => !at.startsWith('--'))
  if (verb === 'survey' && batch && !head && (args.includes('--heads') !== args.includes('--book'))
      && (validHeads || book)) {
    return surveyBatch({ heads, book }, out, options)
  }
  if (verb === 'check' && !head && !book && validHeads && out) return checkBatch(heads, out, options)
  if (head && !batch) {
    if (verb === 'survey') return survey(head, out || defaultOut(head), options)
    if (verb === 'apply') {
      const answers = opt('--answers')
      if (answers) return apply(head, out || defaultOut(head), answers, options)
    }
    if (verb === 'check') return check(head, out || defaultOut(head), options)
  }
  throw usage()
}

function main() {
  const result = runDialogue(process.argv.slice(2))
  console.log(JSON.stringify(result))
  process.exitCode = result.ok === false ? 1 : 0
}

if (import.meta.main) {
  try { main() }
  catch (error) { console.error(error.message); process.exitCode = error.exitCode || 1 }
}
