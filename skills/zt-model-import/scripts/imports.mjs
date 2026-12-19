// node imports.mjs plan <modelHead> [--json]
// node imports.mjs apply <modelHead> [--only <root,root,...>]
// node imports.mjs check <modelHead> [--json]
// node imports.mjs check-plan <modelHead> [--json]
// Lets one model use other models' building blocks without copying them (#205,
// docs/model-shared-blocks-proposal.md). A building block is imported by a line of the Model Card's
// **引入** section: `单卡 [[X]]` takes the Card X, `整块 [[X]]` takes X with every part under its Side
// successors and the parts of its home model they rest on (its closure), `整块 [[<Model Card>]]` a
// whole model.
//   plan   proposes the import lines the model needs, from get_model:
//            premise      a part this model rests on that lives in another model (a closure fault);
//                         one 整块 line when several such premises lie in one block
//            upgrade      a 单卡 import whose tolerated premises its home model holds: 整块 brings them in
//            legacy       a （共用） line of 结构 (the older form): an import line instead
//            false share  a part of another model that the Model Card only mentions, but a part of
//                         this model rests on it: an import line
//          and names, for the reader: a rests-on Link to a whole Model Card (rest on its parts), a
//          premise that is no model's part (restate it or link it as a neighbour), a possible copy (an
//          own part that only corresponds to a part of another model: import that part and keep only
//          the change, as a variant that specializes it), and a false share nothing rests on (move the
//          comparison to a part).
//   apply  writes the proposed lines into the Model Card (only those named with --only) and reads
//          the model again; a locked tree is refused.
//   check  exit 0 when the model has no import fault (import_target, import_cycle), no premise in
//          another model and no legacy line; tolerated premises, false shares and copies are advice.

/** Whether `at` lies in the block of `root`: the root, or a Card under one of its Side successors. */
export const inBlock = (at, root) => at === root || (at.startsWith(root + '|') && /^[a-z]/.test(at.slice(root.length + 1)))
const targetOf = (line) => (line.match(/\[\[([^\]@]+)\]\]/) || [])[1] || null
const HEADER = /^\s*(\*\*[^*]+\*\*|#{1,4}\s|来源[：:])/
const afterColon = (note) => (note || '').replace(/^[^：:]*[：:]\s*/, '')

/** The roots to import from a list of candidate addresses: a candidate inside another's block is
 * absorbed by that one's 整块 line. */
function grouped(addresses) {
  const out = []
  for (const at of addresses) {
    if (addresses.some((other) => other !== at && inBlock(at, other))) continue
    const absorbed = addresses.filter((other) => other !== at && inBlock(other, at))
    out.push({ root: at, absorbed })
  }
  return out
}

/** Whether a borrowed or outside target is a cross-level singleton use that must stay `单卡` (never
 * grouped or upgraded to `整块` merely because its home model holds its premises):
 * 1. Empirical model: only `假说` parts rest on a formal `结果` (docs/empirical-models-proposal.md §7, §9.4).
 * 2. Formal model: only `校准` parts rest on an empirical `估计` or `参数` (docs/formal-models-proposal.md §7, §9.4). */
export function isSingletonImport(root, m, own, roleOf, homeInfoOf, closureConsumers = new Map()) {
  const fromSet = new Set()
  for (const r of m.relations || []) {
    if (r.kind === 'rests-on' && r.to === root && own.has(r.from)) fromSet.add(r.from)
  }
  for (const fromAddr of closureConsumers.get(root) || []) {
    if (own.has(fromAddr)) fromSet.add(fromAddr)
  }
  const from = [...fromSet]
  if (!from.length) return false
  const target = homeInfoOf.get(root) || {}
  if (m.level === 'empirical') {
    const allHyp = from.every((a) => roleOf.get(a) === 'hypothesis' || /^假说/.test(target.consumerFacet?.get(a) || ''))
    if (!allHyp) return false
    // Explicit documented pair: empirical Hypothesis -> formal Result (never protect a formal Setting or empirical data/spec).
    const isFormalResult =
      target.homeRole === 'result' ||
      ((!target.homeLevel || target.homeLevel === 'formal') && /^结果/.test(target.facet || ''))
    // Backward-compatible fallback when a minimal fixture omits target facet/home_role entirely.
    const unspecifiedTarget = !target.homeRole && !target.homeLevel && !target.facet
    return isFormalResult || unspecifiedTarget
  }
  if (m.level === 'formal' && !m.form) {
    const allCal = from.every((a) => roleOf.get(a) === 'calibration' || /^校准/.test(target.consumerFacet?.get(a) || ''))
    if (!allCal) return false
    const isEmpiricalEstimate =
      target.homeRole === 'estimate' ||
      target.homeRole === 'parameter' ||
      ((!target.homeLevel || target.homeLevel === 'empirical') && /^(?:估计|参数)/.test(target.facet || ''))
    return isEmpiricalEstimate
  }
  return false
}

/** The plan for one model (`m`: get_model of its Model Card). `changes` are import lines to write;
 * `manual` and `advice` are for the reader. */
export function propose(m) {
  const b = m.build || {}
  const order = b.order || []
  const own = new Set(order.filter((o) => o.line !== 'shared').map((o) => o.address))
  const imports = m.imports || []
  const changes = []
  const manual = []
  const advice = []
  const roleOf = new Map(order.map((o) => [o.address, o.role]))
  const consumerFacet = new Map(order.map((o) => [o.address, o.facet || '']))
  const homeInfoOf = new Map()
  for (const o of order) {
    homeInfoOf.set(o.address, { homeLevel: o.home_level || null, homeRole: o.home_role || null, facet: o.facet || '', consumerFacet })
  }
  // Premises in other models: collect EVERY consumer (`closure[].from`) per target before grouping.
  const outside = new Map()
  const closureConsumers = new Map()
  for (const c of b.closure || []) {
    const card = c.card || {}
    if (card.type === 'model' && card.facet && (card.models || []).length) {
      if (!outside.has(c.to)) outside.set(c.to, c)
      if (!closureConsumers.has(c.to)) closureConsumers.set(c.to, new Set())
      if (c.from) closureConsumers.get(c.to).add(c.from)
      if (!homeInfoOf.has(c.to)) {
        homeInfoOf.set(c.to, {
          homeLevel: card.home_level || card.level || null,
          homeRole: card.home_role || card.role || null,
          facet: card.facet || '',
          consumerFacet,
        })
      }
    } else if (card.type === 'model' && !card.facet) {
      manual.push({ kind: 'whole model', from: c.from, target: c.to, fix: `${c.from} rests on the Model Card ${c.to}: rest on the part of it the step uses, and import that part` })
    } else {
      manual.push({ kind: 'not a part', from: c.from, target: c.to, fix: `${c.from} rests on ${c.to}, which is no model's part: restate it in a part of this model, or keep it as a neighbour` })
    }
  }
  // Keep cross-level singletons (empirical Hypothesis -> formal Result; formal Calibration -> empirical Estimate)
  // out of `grouped()` so sibling/descendant premises never pull them into `整块` — across both initial AND repeat plans.
  const singletonOutside = []
  const groupableOutside = []
  for (const addr of outside.keys()) {
    if (isSingletonImport(addr, m, own, roleOf, homeInfoOf, closureConsumers)) singletonOutside.push(addr)
    else groupableOutside.push(addr)
  }
  const legacySingletons = imports
    .filter((x) => x.mode === 'legacy' && isSingletonImport(x.root, m, own, roleOf, homeInfoOf, closureConsumers))
  const existingSingletons = imports
    .filter((i) => i.mode === 'card' && isSingletonImport(i.root, m, own, roleOf, homeInfoOf, closureConsumers))
    .map((i) => i.root)
  const protectedSingletons = [...new Set([...singletonOutside, ...existingSingletons, ...legacySingletons.map((i) => i.root)])]
  const enclosedBy = (root) => protectedSingletons.filter((s) => s !== root && inBlock(s, root))

  for (const addr of singletonOutside) {
    const c = outside.get(addr)
    changes.push({ why: 'premise', root: addr, mode: '单卡', text: c.card.title || afterColon(c.note), absorbed: [] })
  }
  for (const g of grouped(groupableOutside)) {
    const c = outside.get(g.root)
    const wantsBlock = g.absorbed.length > 0
    const enclosed = wantsBlock ? enclosedBy(g.root) : []
    if (enclosed.length) {
      // Withhold any enclosing 整块 from auto-apply so it cannot override a pending or existing protected 单卡 singleton.
      manual.push({
        kind: 'mixed singleton',
        from: c.from,
        target: g.root,
        fix: `${g.root} encloses cross-level singleton target(s) ${enclosed.join(', ')}: withheld from auto-apply; decide whether this model truly needs 整块 [[${g.root}]] or separate 单卡 imports`,
      })
      continue
    }
    changes.push({ why: 'premise', root: g.root, mode: wantsBlock ? '整块' : '单卡', text: c.card.title || afterColon(c.note), absorbed: g.absorbed })
  }
  // 单卡 imports whose home model holds their tolerated premises. Cross-level singletons stay 单卡,
  // and any parent 整块 upgrade that would enclose a protected singleton is withheld for manual review.
  for (const i of imports.filter((x) => x.mode === 'card')) {
    if (isSingletonImport(i.root, m, own, roleOf, homeInfoOf, closureConsumers)) continue
    if ((b.tolerated || []).some((t) => t.part === i.root && (t.premise?.models || []).includes(i.home))) {
      const enclosed = enclosedBy(i.root)
      if (enclosed.length) {
        manual.push({
          kind: 'mixed singleton',
          from: m.head?.address || i.root,
          target: i.root,
          fix: `upgrading ${i.root} to 整块 would enclose cross-level singleton target(s) ${enclosed.join(', ')}: withheld from auto-apply for review`,
        })
        continue
      }
      changes.push({ why: 'upgrade', root: i.root, mode: '整块', text: '', absorbed: [] })
    }
  }
  // Legacy （共用） lines.
  const legacy = imports.filter((x) => x.mode === 'legacy')
  const legacyGroupable = legacy.filter((x) => !isSingletonImport(x.root, m, own, roleOf, homeInfoOf, closureConsumers))
  for (const i of legacySingletons) {
    changes.push({ why: 'legacy', root: i.root, mode: '单卡', text: i.title || '', absorbed: [] })
  }
  for (const g of grouped(legacyGroupable.map((x) => x.root))) {
    const i = legacy.find((x) => x.root === g.root)
    const brought = (b.tolerated || []).some((t) => (t.part === g.root || g.absorbed.includes(t.part)) && (t.premise?.models || []).includes(i.home))
    const wantsBlock = g.absorbed.length > 0 || brought
    const enclosed = wantsBlock ? enclosedBy(g.root) : []
    if (enclosed.length) {
      manual.push({
        kind: 'mixed singleton',
        from: m.head?.address || g.root,
        target: g.root,
        fix: `converting legacy share ${g.root} to 整块 would enclose cross-level singleton target(s) ${enclosed.join(', ')}: withheld from auto-apply for review`,
      })
      continue
    }
    changes.push({ why: 'legacy', root: g.root, mode: wantsBlock ? '整块' : '单卡', text: i.title || '', absorbed: g.absorbed })
  }
  // False shares: imported when a part of this model rests on them, else left to the reader.
  const rel = m.relations || []
  for (const f of b.false_share || []) {
    if (rel.some((r) => own.has(r.from) && r.to === f.target && r.kind === 'rests-on')) {
      changes.push({ why: 'false share', root: f.target, mode: '单卡', text: afterColon(f.note) || f.target, absorbed: [] })
    } else {
      advice.push({ kind: 'false share', target: f.target, fix: `the Model Card mentions ${f.target} of another model, which makes it a member: move the comparison to a part, or import it if a part rests on it` })
    }
  }
  // Possible copies: an own part that only corresponds to a part of another model.
  const shared = new Set(order.filter((o) => o.line === 'shared').map((o) => o.address))
  const copies = [
    ...rel.filter((r) => own.has(r.from) && shared.has(r.to) && r.kind === 'corresponds').map((r) => [r.from, r.to]),
    ...(m.neighbours || []).filter((n) => n.way === 'out' && own.has(n.from) && n.kind === 'corresponds' && n.card?.type === 'model' && n.card?.facet).map((n) => [n.from, n.to]),
  ].filter(([from, to]) => !rel.some((r) => r.from === from && r.to === to && r.kind === 'rests-on'))
  for (const [part, other] of copies) {
    manual.push({ kind: 'copy', from: part, target: other, fix: `${part} corresponds to ${other} of another model: if it restates it, import ${other} and keep in ${part} only what this model changes: a variant that rests on it (依赖 [[${other}]]) and says how it differs (放宽 [[${other}]] for a relaxed assumption, 特例 for a special case)` })
  }
  return { head: m.head?.address, changes, manual, advice }
}

/** A Model Card body with the import lines of `changes`: a new root gets a line, an upgrade rewrites
 * the mode word of its line, a root a 整块 line absorbs loses its own line, and the legacy （共用）
 * lines of these roots leave 结构. The 引入 section is made before 结构 when there is none. */
export function rewrite(body, changes) {
  const roots = new Set(changes.map((c) => c.root))
  const absorbed = new Set(changes.flatMap((c) => c.absorbed))
  let lines = body.replace(/\r/g, '').split('\n').filter((l) => !(l.includes('（共用）') && (roots.has(targetOf(l)) || absorbed.has(targetOf(l)))))
  const start = lines.findIndex((l) => /^\s*(\*\*引入\*\*|#{1,4}\s*引入)/.test(l))
  const line = (c) => `- ${c.mode} [[${c.root}]]：${c.text || c.root}`
  if (start < 0) {
    let at = lines.findIndex((l) => /^\s*(\*\*结构\*\*|#{1,4}\s*结构)/.test(l))
    if (at < 0) at = lines.findIndex((l) => /^\s*来源[：:]/.test(l))
    if (at < 0) at = lines.length
    lines.splice(at, 0, '**引入**', '', ...changes.map(line), '')
    return lines.join('\n').replace(/\n{3,}/g, '\n\n').trimEnd()
  }
  let end = start + 1
  while (end < lines.length && !HEADER.test(lines[end])) end++
  const section = lines.slice(start + 1, end)
    .filter((l) => !absorbed.has(targetOf(l)))
    .map((l) => {
      const c = changes.find((x) => x.root === targetOf(l))
      return c ? l.replace(/^(\s*[-*]\s*)(单卡|整块)?\s*/, `$1${c.mode} `) : l
    })
  const have = new Set(section.map(targetOf).filter(Boolean))
  while (section.length && !section[section.length - 1].trim()) section.pop()
  section.push(...changes.filter((c) => !have.has(c.root)).map(line), '')
  lines.splice(start + 1, end - start - 1, ...section)
  return lines.join('\n').replace(/\n{3,}/g, '\n\n').trimEnd()
}

/** The gate: faults that keep the model's imports from being right, and advice. */
export function audit(m, p = propose(m)) {
  const b = m.build || {}
  const faults = [
    ...(b.import_target || []).map((f) => ({ kind: 'import target', target: f.target, fix: f.fix })),
    ...(b.import_cycle || []).map((f) => ({ kind: 'import cycle', target: f.to, fix: f.fix })),
    ...(b.closure || []).filter((c) => c.card?.type === 'model' && c.card?.facet && (c.card.models || []).length)
      .map((c) => ({ kind: 'outside premise', target: c.to, fix: `${c.from} rests on ${c.to} of ${c.card.models[0]}: import it (plan proposes the line)` })),
    ...(m.imports || []).filter((i) => i.mode === 'legacy').map((i) => ({ kind: 'legacy share', target: i.root, fix: `${i.root} is shared by a （共用） line: write it as an import line (plan proposes it)` })),
  ]
  const advice = [
    ...(b.tolerated || []).map((t) => ({ kind: 'tolerated', target: t.premise?.address, fix: `${t.part} rests on ${t.premise?.address}, which stays in its home model: a reader leaves this model there` })),
    ...p.advice,
    ...p.manual.filter((x) => x.kind === 'copy'),
  ]
  return { head: m.head?.address, ok: faults.length === 0, faults, advice }
}

export async function runImports([step, head, ...rest], { client, stdout = console.log, stderr = console.error } = {}) {
  if (!['plan', 'apply', 'check', 'check-plan'].includes(step) || !head) {
    stderr('usage: node imports.mjs plan|apply|check|check-plan <modelHead> [--json] [--only root,...]')
    return 2
  }
  const { reads, writes, model } = client ?? await import('./zt.mjs')
  const m = model(head)
  if (!m?.head || m.head.address !== head) {
    stderr(`${head} is not a Model Card${m?.head ? `: it belongs to the model ${m.head.address}; give that address` : ''}`)
    return 2
  }
  const json = rest.includes('--json')
  if (step === 'check-plan') {
    const plan = propose(m)
    stdout(JSON.stringify({ check: audit(m, plan), plan }, null, 2))
    return 0
  }
  if (step === 'check') {
    const r = audit(m)
    if (json) stdout(JSON.stringify(r, null, 2))
    else {
      for (const f of r.faults) stdout(`fault (${f.kind}): ${f.fix}`)
      for (const a of r.advice) stdout(`advice (${a.kind}): ${a.fix}`)
      stdout(r.ok ? `imports: ${head} takes what it uses from other models by import lines` : `imports: ${r.faults.length} fault(s); run plan, then apply`)
    }
    return r.ok ? 0 : 1
  }
  const p = propose(m)
  if (step === 'plan') {
    if (json) stdout(JSON.stringify(p, null, 2))
    else {
      for (const c of p.changes) stdout(`${c.why}: ${c.mode} [[${c.root}]]${c.absorbed.length ? ` (absorbs ${c.absorbed.join(', ')})` : ''}`)
      for (const x of p.manual) stdout(`by hand (${x.kind}): ${x.fix}`)
      for (const x of p.advice) stdout(`advice (${x.kind}): ${x.fix}`)
      stdout(p.changes.length ? `${p.changes.length} import line(s) to write: node imports.mjs apply ${head}` : 'nothing to import')
    }
    return 0
  }
  const tree = head.split('/')[0]
  const locked = reads([{ tool: 'list_trees', arguments: {} }])[0].trees.some((t) => t.tree === tree && t.locked)
  if (locked) { stderr(`${tree} is locked: ask the owner to unlock it`); return 1 }
  const onlyAt = rest.indexOf('--only')
  const only = onlyAt >= 0 ? new Set((rest[onlyAt + 1] || '').split(',').filter(Boolean)) : null
  const changes = p.changes.filter((c) => !only || only.has(c.root))
  if (!changes.length) { stdout('nothing to write'); return 0 }
  const observed = reads([{ tool: 'get_card', arguments: { at: head } }])
  const [card] = observed
  if (observed.length !== 1 || card?.address !== head || typeof card.body !== 'string'
      || typeof card.text !== 'string' || !card.text || card.term_links === 'label') {
    stderr(`no raw Card text for ${head}`)
    return 1
  }
  const plannedArchive = m.archive_identity
  const currentArchive = card.archive_identity
  const archiveChanged = (plannedArchive != null || currentArchive != null)
    && (typeof plannedArchive?.id !== 'string' || plannedArchive.id !== currentArchive?.id
      || typeof plannedArchive.path !== 'string' || plannedArchive.path !== currentArchive?.path)
  if (card.body !== m.head.body || typeof card.title !== 'string' || card.title !== m.head.title
      || typeof m.head.card_id !== 'string' || !m.head.card_id || card.card_id !== m.head.card_id
      || !Number.isSafeInteger(m.archive_revision) || card.archive_revision !== m.archive_revision
      || archiveChanged) {
    stderr(`${head} changed since planning; run plan again`)
    return 1
  }
  const r = writes([{ tool: 'edit_card', arguments: { at: head, base: card.text, body: rewrite(card.body, changes) } }], [head])
  if (r.errors.length || r.ok !== 1) { stderr(r.errors.join('\n') || `no confirmed write for ${head}`); return 1 }
  const after = audit(model(head))
  stdout(`wrote ${changes.length} import line(s); tolerated ${(m.build.tolerated || []).length} -> ${after.advice.filter((a) => a.kind === 'tolerated').length}; ${after.ok ? 'check passes' : `${after.faults.length} fault(s) left: run plan again`}`)
  return after.ok ? 0 : 1
}

if (import.meta.main) process.exitCode = await runImports(process.argv.slice(2))
