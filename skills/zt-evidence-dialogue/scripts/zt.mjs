// Shared helper for the zt-model-fold, zt-model-settings, zt-model-restructure, zt-model-import and zt-evidence-dialogue scripts (each skill carries a copy): runs `zt-digest call` on a JSON array of
// {tool, arguments} and parses its output. Temp files go to the OS temp folder.
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { execFileSync } from 'node:child_process'

let tmp
let seq = 0

/** Runs the calls; returns the raw output text. `allow` (addresses) limits writes; `movesLog` collects rename maps. */
export function call(calls, { allow, movesLog } = {}) {
  tmp ??= fs.mkdtempSync(path.join(os.tmpdir(), 'zt-restructure-'))
  const file = path.join(tmp, `calls-${++seq}.json`)
  fs.writeFileSync(file, JSON.stringify(calls))
  const args = ['call', file]
  if (allow) {
    const allowFile = path.join(tmp, `allow-${seq}.txt`)
    fs.writeFileSync(allowFile, allow.join('\n') + '\n')
    args.push('-Allow', allowFile)
  }
  if (movesLog) args.push('-Moves', movesLog)
  // zt-digest exits 1 when any call in the batch fails; its output still names every call's result.
  try {
    return execFileSync('zt-digest', args, { maxBuffer: 1 << 28 }).toString()
  } catch (e) {
    if (e.stdout && /^\d+ (ok|error) /m.test(e.stdout.toString())) return e.stdout.toString()
    throw e
  }
}

/** zt-digest call prints an indexed success prefix and stops at the first error. */
function responses(calls, output) {
  const done = []
  const lines = output.split(/\r?\n/)
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i]
    const sp = line.indexOf(' ')
    if (sp < 0) continue
    const index = line.slice(0, sp)
    if (!/^\d+$/.test(index)) continue
    const payload = line.slice(sp + 1)
    if (Number(index) !== done.length || done.length === calls.length) {
      throw new Error(`zt response index ${index} out of sequence (expected ${done.length} of ${calls.length})`)
    }
    if (payload.startsWith('error ')) {
      const details = /^[\s\S]+? (\{"[\s\S]*\})$/.exec(lines[i + 1] || '')
      return { done, error: { message: payload.slice(6), ...(details && JSON.parse(details[1])) } }
    }
    done.push(payload.startsWith('ok ') ? { address: payload.slice(3) } : JSON.parse(payload))
  }
  if (done.length !== calls.length) throw new Error(`zt returned ${done.length} results for ${calls.length} calls`)
  return { done }
}

const request = (tool, args) => ({ tool, arguments: args })
const cardRequest = addresses => request('get_cards', { addresses, view: 'text' })

function readError(tool, error) {
  return Object.assign(new Error(`${tool}: ${error.message}`), { code: error.code || error.error, details: error })
}

export function createZt(transport = call) {
  const exchange = (calls, options) => calls.length ? responses(calls, transport(calls, options)) : { done: [] }

  function readBatches(calls, observe = () => {}, split = () => []) {
    const results = []
    let pending = calls
    // Bound process output even when multiple replies approach the 8 MiB per-call limit.
    while (pending.length) {
      const chunk = pending.slice(0, 20)
      const { done, error } = exchange(chunk)
      for (const [index, value] of done.entries()) {
        if (!value || typeof value !== 'object' || Array.isArray(value)) {
          throw new Error(`${chunk[index].tool} returned no JSON object`)
        }
        observe(value, chunk[index])
      }
      results.push(...done)
      if (error) {
        const failed = chunk[done.length]
        const problem = readError(failed.tool, error)
        const smaller = problem.code === 'read_limit' ? split(failed) : []
        if (!smaller.length) throw problem
        pending = [...smaller, ...pending.slice(done.length + 1)]
      } else {
        pending = pending.slice(done.length)
      }
    }
    return results
  }

  function cards(addresses, observe) {
    const calls = []
    for (let i = 0; i < addresses.length; i += 200) calls.push(cardRequest(addresses.slice(i, i + 200)))
    const found = []
    readBatches(calls, (reply, call) => {
      observe?.(reply, call)
      found.push(...orderedCards(call.arguments.addresses, reply))
    }, ({ arguments: { addresses } }) => halves(addresses).map(cardRequest))
    return found
  }

  function treeModels(trees, options = {}) {
    const { revision, observe } = options
    const modelRequest = (tree, heads) => request('get_tree_models', {
      tree, ...(heads?.length && { heads }), ...(revision !== undefined && { expected_archive_revision: revision }),
    })
    const fallback = new Map(trees.map(({ tree, allHeads }) => [tree, allHeads]))
    const models = []
    readBatches(trees.map(({ tree, heads }) => modelRequest(tree, heads)), (reply, call) => {
      observe?.(reply, call)
      const { tree, heads } = call.arguments
      if (reply.complete !== true || !Array.isArray(reply.missing) || reply.missing.length
          || !Array.isArray(reply.models) || reply.count !== reply.models.length
          || reply.models.some((m) => typeof m?.head?.address !== 'string')
          || (heads && (heads.length !== reply.count || heads.some((head, i) => reply.models[i].head.address !== head)))) {
        throw new Error(`get_tree_models returned incomplete or misaligned models for ${tree}`)
      }
      models.push(...reply.models)
    }, ({ arguments: { tree, heads } }) => {
      if (heads) return halves(heads).map(part => modelRequest(tree, part))
      const allHeads = fallback.get(tree)
      return allHeads?.length ? [modelRequest(tree, allHeads)] : []
    })
    return models
  }

  function withRevision(read) {
    for (let attempt = 0; ; attempt++) {
      try {
        const [start] = readBatches([cardRequest([])])
        orderedCards([], start)
        const revision = start.archive_revision
        if (!Number.isSafeInteger(revision)) throw new Error('get_cards omitted a valid archive_revision')
        const identity = JSON.stringify(start.archive_identity)
        const observe = (reply, { tool }) => {
          if (tool === 'list_trees' && reply.archive_revision === undefined) return
          if (!Number.isSafeInteger(reply.archive_revision)) throw new Error(`${tool} omitted a valid archive_revision`)
          if (reply.archive_revision !== revision || (identity !== undefined && reply.archive_identity !== undefined
              && JSON.stringify(reply.archive_identity) !== identity)) {
            throw readError(tool, { code: 'revision_drift', message: `archive changed during read (expected revision ${revision}, got ${reply.archive_revision})` })
          }
        }
        const result = read({
          reads: calls => readBatches(calls, observe),
          cards: addresses => cards(addresses, observe),
          treeModels: trees => treeModels(trees, { revision, observe }),
        })
        // list_trees does not carry a revision on older servers. Bracket it even with no trees.
        const [end] = readBatches([cardRequest([])], observe)
        orderedCards([], end)
        return result
      } catch (error) {
        if (error.code !== 'revision_drift' || attempt === 2) throw error
      }
    }
  }

  function writes(calls, allow) {
    const { done, error } = exchange(calls, { allow })
    return calls.map(({ arguments: { at } }, i) => {
      if (i < done.length) {
        const reply = done[i]
        const refused = reply?.ok === false || reply?.applied === false || reply?.isError === true || reply?.error
        if (!refused && typeof reply?.address === 'string' && reply.address === at) {
          return { ...reply, at, ok: true, error: null }
        }
        return { at, ok: false, error: { code: 'unconfirmed_write', message: `no confirmed write for ${at}` } }
      }
      if (i === done.length) return { at, ok: false, error }
      return { at, ok: false, error: { code: 'not_run', message: 'an earlier write failed' } }
    })
  }

  return { reads: readBatches, writes, cards, treeModels: trees => withRevision(view => view.treeModels(trees)), withRevision }
}

function halves(items) {
  const mid = Math.ceil(items.length / 2)
  return items.length > 1 ? [items.slice(0, mid), items.slice(mid)] : []
}

/** get_cards lists missing occurrences separately. Return an aligned slot even for a missing Card. */
function orderedCards(addresses, reply) {
  const { cards, missing, complete } = reply
  if (!Array.isArray(cards) || !Array.isArray(missing) || cards.length + missing.length !== addresses.length
      || complete !== (missing.length === 0)) {
    throw new Error(`get_cards returned incomplete or misaligned results for ${addresses.length} addresses`)
  }
  let found = 0
  let absent = 0
  return addresses.map(at => {
    const card = cards[found]
    if (card && (card.requested ?? card.address) === at) { found++; return card }
    if (absent < missing.length && missing[absent] === at) { absent++; return null }
    throw new Error(`get_cards returned no aligned result for ${at}`)
  })
}

export const { reads, writes, cards, treeModels, withRevision } = createZt()
export const model = at => reads([request('get_model', { at })])[0]
export const tree = key => reads([request('get_tree', { tree: key })])[0].cards

/** One move; returns the rename map {old: new} for every Card it renumbered. */
export function move(args) {
  tmp ??= fs.mkdtempSync(path.join(os.tmpdir(), 'zt-restructure-'))
  const log = path.join(tmp, `moves-${++seq}.log`)
  const out = call([{ tool: 'move_card', arguments: { ...args, confirm: 'move' } }], { movesLog: log })
  const ok = out.match(/^0 ok (\S+)/m)
  if (!ok) throw new Error(`move ${JSON.stringify(args)} failed: ${out.slice(0, 400)}`)
  const logged = fs.existsSync(log) ? fs.readFileSync(log, 'utf8').trim().split('\n').filter(Boolean).map(l => JSON.parse(l)) : []
  return Object.assign({ [args.at]: ok[1] }, ...logged.map(r => r.moved || {}))
}

/**
 * One reorganization as one batch (zt 0.51, PRD #228): `items` are {tool, arguments} tree operations,
 * creates and edits (move_card, move_span, indent, outdent, reorder, relink, delete_card, insert_card,
 * edit_card ...). Every address names the Card that held it when the batch starts, and destinations
 * name Cards (`after`, `side_of`, `before`; never `to`). Previews, then commits under the plan hash,
 * so the items commit together or not at all. Returns the plan: {moved: {start: final}, deleted, ...}.
 */
export function tidy(items, label = 'tidy') {
  const run = `skill/${label}-${process.pid}-${Date.now()}`
  const batch = items.map((item, n) => ({ op_key: `${run}/1/step/i${n}`, client_ref: `t${n}`, ...item }))
  const [preview] = reads([{ tool: 'apply_batch', arguments: { items: batch, preview: true } }])
  if (!preview || preview.complete !== true) throw new Error(`tidy preview refused: ${JSON.stringify(preview ?? call([{ tool: 'apply_batch', arguments: { items: batch, preview: true } }])).slice(0, 800)}`)
  const [done] = reads([{ tool: 'apply_batch', arguments: { items: batch, confirm: preview.plan_hash } }])
  if (!done || done.applied !== true) throw new Error(`tidy commit failed: ${JSON.stringify(done).slice(0, 800)}`)
  return done.plan
}

export const short = (a, head) => (head && a.startsWith(head) ? 'H' + a.slice(head.length) : a)
