// The evidence dialogue of one empirical model (docs/empirical-models-proposal.md §9.5): the conversation of §7
// between its estimates and the rest of the box, found by script, judged by DeepSeek, written by script.
//   node dialogue.mjs survey <head> [--out <dir>]   the candidate pairs and the judge's message files
//   node dialogue.mjs apply  <head> --answers <file> [--out <dir>]   writes the judged Links (agent Cards only)
//   node dialogue.mjs check  <head> [--out <dir>]   every written Link resolves; a second survey proposes nothing
// A candidate pair is one estimate of this model and one Card elsewhere that may state the same estimand: an
// estimate part of another empirical model, or a Finding Card of another book, whose text shares a Term with this
// model's estimand (a Term link `[[label@address]]`, or a Term the zt-term-sync pass linked to it). A pair that
// is already linked either way is never proposed again.
import crypto from 'node:crypto'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'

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

/**
 * The other side of the dialogue, read from every Literature tree (`get_tree` replies): the heads of the other
 * empirical models, and the Finding Cards of the other books. search_cards stops at 200 rows and has no paging.
 */
export function otherSide(trees, head) {
  const key = head.split('/')[0]
  const rows = trees.flatMap((t) => t.cards || [])
  return {
    heads: rows.filter((r) => r.type === 'model' && r.level === 'empirical' && !r.head && r.address !== head).map((r) => r.address),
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
  const rawLines = String(body || '').replace(/\r\n?/g, '\n').split('<!-- zt:reverse-links -->')[0].split('\n')
  const kept = []
  let inCorr = false
  for (const l of rawLines) {
    if (l.trim().replace(/[：:]$/, '') === '**对应**') { inCorr = true; continue }
    if (inCorr) {
      if (/^\s*\*\*[^*]+\*\*\s*[：:]?\s*$/.test(l) || /^\s*(来源|出处|Source)\s*[：:]/.test(l)) inCorr = false
      else continue
    }
    if (/^\s*(来源|出处|Source)\s*[：:]/.test(l)) continue
    kept.push(l)
  }
  const text = kept.join('\n')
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
 * The candidate pairs, not already linked either way. `ours`: [{address, body, terms, specific}] (estimateTerms),
 * `theirs`: [{address, body, kind, own, head}]: `own` the Terms of their Card's text, `head` its model head's Terms
 * (empty for a Finding Card). A specific estimate pairs with a Card whose own text shares one of its Terms; an
 * estimate without Terms of its own pairs with a Card in another book that shares a head Term in its text or its
 * head (within-book head-term-only fallback pairs are suppressed to avoid N×M book-wide topic noise, O4).
 */
export function pairsFor(ours, theirs) {
  const pairs = []
  for (const t of theirs) {
    const tBook = String(t.address || '').split('/')[0]
    for (const o of ours) {
      const sameBook = String(o.address || '').split('/')[0] === tBook
      if (sameBook && !o.specific) continue
      const own = t.frame ? new Set([...t.own].filter((x) => !t.frame.has(x))) : t.own
      const pool = o.specific ? own : new Set([...own, ...t.head])
      const shared = [...pool].filter((x) => o.terms.has(x))
      if (!shared.length) continue
      const linked = linkTargets(o.body).includes(t.address) || linkTargets(t.body).includes(o.address)
      if (linked) continue
      pairs.push({ id: `p${pairs.length + 1}`, from: o.address, to: t.address, from_fp: o.statement_fingerprint, to_fp: t.statement_fingerprint, from_sk: statementKey(o.body), to_sk: statementKey(t.body), kind: t.kind, shared })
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

/** A body with one more line in its `**对应**` section (made when missing); none when the Link is there already. */
export function withCorrespondence(body, target, line) {
  if (linkTargets(body).includes(target)) return null
  const lines = String(body || '').split('\n')
  const at = lines.findIndex((l) => l.trim() === '**对应**')
  if (at >= 0) {
    let end = at + 1
    while (end < lines.length && lines[end].trim() && !/^\s*\*\*[^*]+\*\*\s*$/.test(lines[end]) && !/^\s*来源[：:]/.test(lines[end])) end++
    lines.splice(end, 0, line)
    return lines.join('\n')
  }
  const source = lines.findIndex((l) => /^\s*来源[：:]/.test(l))
  const block = ['**对应**', line, '']
  if (source >= 0) lines.splice(source, 0, ...block)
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

async function box() {
  const { reads, writes, model, cards } = await import('./zt.mjs')
  return { reads, writes, model, cards }
}

async function survey(head, out) {
  const { reads, model, cards } = await box()
  const m = model(head)
  if (m.level !== 'empirical') throw new Error(`${head} is not an empirical model (level ${m.level})`)
  const order = m.build.order || []
  const ourAddresses = order.filter((o) => ['estimate', 'parameter'].includes(o.role) && o.line !== 'shared').map((o) => o.address)
  const ours = cards(ourAddresses)
  // Term equivalences: each Term of our estimand and its zt-term-sync Links to Term Cards.
  // Batch get_card reads (40 per process) instead of spawning one zt-digest process per Term Card.
  const equivalents = new Map()
  const rawHeadTerms = headTerms(m.head)
  const ourFrame = frameTerms(ours.map((c) => termTargets(`${c.title}\n${c.body}`)))
  const allTermAddrs = [...new Set([
    ...rawHeadTerms,
    ...ours.flatMap((c) => termTargets(`${c.title}\n${c.body}`).filter((t) => !ourFrame.has(t))),
  ])]
  const termByAddr = new Map()
  for (let i = 0; i < allTermAddrs.length; i += 40) {
    const chunk = allTermAddrs.slice(i, i + 40)
    const got = reads(chunk.map((at) => ({ tool: 'get_card', arguments: { at } })))
    for (const c of got) if (c && c.address) termByAddr.set(c.address, c)
  }
  const equiv = (t) => {
    if (!equivalents.has(t)) {
      const c = termByAddr.get(t)
      if (!c) {
        equivalents.set(t, [])
      } else if (typeof c.body === 'string') {
        const broken = new Set((c.outbound || []).filter((l) => l.broken).map((l) => l.address))
        equivalents.set(t, termSyncEquivs(c.body).filter((addr) => !broken.has(addr)))
      } else {
        equivalents.set(t, (c.outbound || []).filter((l) => l.kind !== 'term' && !l.broken).map((l) => l.address))
      }
    }
    return equivalents.get(t)
  }
  const widened = (terms) => widen(terms, new Map(terms.map((t) => [t, equiv(t)])))
  const estimandTerms = widened(rawHeadTerms)
  const oursTerms = ours.map((c) => ({ ...c, ...estimateTerms('', estimandTerms, widened(termTargets(`${c.title}\n${c.body}`).filter((t) => !ourFrame.has(t))), ourFrame) }))
  // Their side: the estimates of every other empirical model (with their head's Terms), and the Finding Cards of
  // other books. Batch get_model (20 per process) and get_cards across all models to avoid N*2 process starts.
  const literature = reads([{ tool: 'list_trees', arguments: {} }])[0].trees.filter((t) => t.kind === 'literature')
  const side = otherSide(reads(literature.map((t) => ({ tool: 'get_tree', arguments: { tree: t.tree } }))), head)
  const theirs = []
  const ownTerms = (c) => new Set(termTargets(`${c.title}\n${c.body}`))
  const otherModels = []
  for (let i = 0; i < side.heads.length; i += 20) {
    const chunk = side.heads.slice(i, i + 20)
    otherModels.push(...reads(chunk.map((at) => ({ tool: 'get_model', arguments: { at } }))))
  }
  const modelSpecs = otherModels.map((other) => ({
    theirHead: new Set(headTerms(other.head)),
    addresses: (other.build.order || []).filter((o) => ['estimate', 'parameter'].includes(o.role) && o.line !== 'shared').map((o) => o.address),
  }))
  const allTheirEstimateAddrs = [...new Set(modelSpecs.flatMap((s) => s.addresses))]
  const theirCardByAddr = new Map(cards(allTheirEstimateAddrs).map((c) => [c.address, c]))
  for (const { theirHead, addresses } of modelSpecs) {
    const theirCards = addresses.map((a) => theirCardByAddr.get(a)).filter(Boolean)
    const frame = frameTerms(theirCards.map((c) => [...ownTerms(c)]))
    for (const c of theirCards) theirs.push({ ...c, kind: 'estimate', own: ownTerms(c), frame, head: theirHead })
  }
  for (const c of cards(side.findings)) theirs.push({ ...c, kind: 'finding', own: ownTerms(c), head: new Set() })
  // A pair judged before (by this model's survey or the other model's) is not judged again.
  const pairs = unjudged(pairsFor(oursTerms, theirs), judgedKeys(readJudged()))
  const { total_terms, synced_terms } = termSyncStats(equivalents)
  const sid = surveyId(head, pairs)
  const text = (at) => { const c = [...ours, ...theirs].find((x) => x.address === at); return `${c.title}\n\n${c.body}` }
  fs.mkdirSync(out, { recursive: true })
  // Remove stale answer/audit/applied files from an earlier survey so reused p1..pN IDs or old apply results can never be misread.
  for (const f of fs.readdirSync(out)) {
    if (/^(?:answers(?:-\d+)?\.jsonl|audit_same_true\.json|applied\.json)$/.test(f)) fs.rmSync(path.join(out, f))
  }
  fs.writeFileSync(path.join(out, 'pairs.json'), JSON.stringify({ head, survey_id: sid, estimand_terms: [...estimandTerms], synced_terms, total_terms, pairs }, null, 2))
  const files = writeMessages(out, head, messages(pairs, text))
  return { head, survey_id: sid, ours: ours.length, theirs: theirs.length, pairs: pairs.length, synced_terms, total_terms, messages: files }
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

async function apply(head, out, answersFile) {
  const { reads, writes } = await box()
  const { pairs } = JSON.parse(fs.readFileSync(path.join(out, 'pairs.json'), 'utf8'))
  const answers = fs.readFileSync(answersFile, 'utf8').split(/\r?\n/).map((l) => l.trim()).filter((l) => l.startsWith('{')).map((l) => JSON.parse(l))
  const links = linksFromAnswers(pairs, answers)
  const calls = []
  const bodies = new Map()
  const body = (at) => {
    if (!bodies.has(at)) bodies.set(at, reads([{ tool: 'get_card', arguments: { at } }])[0])
    return bodies.get(at)
  }
  const plannedTargets = new Map()
  for (const l of links) {
    const targets = []
    for (const [at, target, line] of [[l.from, l.to, l.line], ...(l.back ? [[l.to, l.from, l.back]] : [])]) {
      const card = body(at)
      // A human Card is never a carrier.
      if (!card || card.workspace !== 'agent') continue
      targets.push(at)
      const next = withCorrespondence(card.body, target, line)
      if (next) { card.body = next; calls.push({ tool: 'edit_card', arguments: { at, body: next } }) }
    }
    plannedTargets.set(l.pair, targets)
  }
  const merged = new Map()
  for (const c of calls) merged.set(c.arguments.at, c)
  // Write links FIRST before persisting positive judgments so a failed/interrupted write never silently
  // suppresses the pair on the next survey (Astra #16).
  const result = merged.size ? writes([...merged.values()]) : { ok: 0, errors: [] }
  const failedAt = new Set((result.errors || []).map((e) => e?.at || e?.arguments?.at || '').filter(Boolean))
  const writeFailedAll = (result.errors || []).length > 0 && failedAt.size === 0
  const byId = new Map(pairs.map((p) => [p.id, p]))
  const judged = answers
    .filter((a) => byId.has(a.pair))
    .filter((a) => {
      if (a.same !== true) return true
      if (writeFailedAll) return false
      const targets = plannedTargets.get(a.pair) || []
      return targets.every((at) => !failedAt.has(at))
    })
    .map((a) => ({ from: byId.get(a.pair).from, to: byId.get(a.pair).to, from_fp: byId.get(a.pair).from_fp, to_fp: byId.get(a.pair).to_fp, from_sk: byId.get(a.pair).from_sk, to_sk: byId.get(a.pair).to_sk, same: a.same, kind: a.kind, verdict: a.verdict, head, at: new Date().toISOString() }))
  if (judged.length) {
    fs.mkdirSync(path.dirname(judgedFile()), { recursive: true })
    fs.appendFileSync(judgedFile(), judged.map((j) => `${JSON.stringify(j)}\n`).join(''))
  }
  fs.writeFileSync(path.join(out, 'applied.json'), JSON.stringify({ head, links, written: [...merged.keys()], errors: result.errors }, null, 2))
  return { head, links: links.length, written: merged.size, errors: result.errors.length }
}

async function check(head, out) {
  const { reads } = await box()
  const applied = readApplied(out)
  const broken = []
  const missing = []
  for (const l of applied.links) {
    const fromCard = reads([{ tool: 'get_card', arguments: { at: l.from } }])[0]
    const toCard = reads([{ tool: 'get_card', arguments: { at: l.to } }])[0]
    if (!fromCard) broken.push(l.from)
    if (!toCard) broken.push(l.to)
    if (fromCard && fromCard.workspace === 'agent' && !linkTargets(section(fromCard.body, '对应')).includes(l.to)) {
      missing.push(`${l.from}->${l.to}`)
    }
    if (l.back && toCard && toCard.workspace === 'agent' && !linkTargets(section(toCard.body, '对应')).includes(l.from)) {
      missing.push(`${l.to}->${l.from}`)
    }
  }
  const again = await survey(head, path.join(out, 'second'))
  const judged = new Set(applied.links.map((l) => `${l.from}>${l.to}`))
  const fresh = JSON.parse(fs.readFileSync(path.join(out, 'second', 'pairs.json'), 'utf8')).pairs.filter((p) => judged.has(`${p.from}>${p.to}`))
  return { head, broken: broken.length, missing_links: missing.length, proposed_again: fresh.length, ok: !broken.length && !missing.length && !fresh.length }
}

async function main() {
  const [verb, head, ...rest] = process.argv.slice(2)
  const opt = (name) => { const i = rest.indexOf(name); return i >= 0 ? rest[i + 1] : null }
  if (!verb || !head) { console.error('usage: node dialogue.mjs survey|apply|check <head> [--out <dir>] [--answers <file>]'); process.exit(2) }
  const out = opt('--out') || path.join(os.tmpdir(), 'zt-evidence-dialogue', head.replace(/[^A-Za-z0-9]+/g, '-'))
  const result = verb === 'survey' ? await survey(head, out) : verb === 'apply' ? await apply(head, out, opt('--answers')) : await check(head, out)
  console.log(JSON.stringify(result))
  process.exit(result.ok === false ? 1 : 0)
}

if (import.meta.main) main()
