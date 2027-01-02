// Owner: Xingtong Chen
// A post-reading pass. All archive IO goes through ZT's agent MCP server.
import fs from 'node:fs'
import path from 'node:path'
import { connect } from '../../zt-original-text-subtree/scripts/lib.mjs'

export const names = ['方法论', '方法论 · 纸面']
export const prefix = '方法论｜'
export const partPrefix = '方法详解｜'
export function unit(label) {
  const [key,slug,parent,...rest]=label.split('.part-')
  check(key && !rest.length && (slug===undefined || /^[a-z0-9-]{1,38}$/.test(slug)) &&
    (parent===undefined || /^[a-z0-9-]{1,38}$/.test(parent) && parent!==slug),'Check unit key '+label)
  return {key,slug,parent,label}
}
export const isMethod = row => /^方法论\s*[｜|：:]/u.test(row.title)
export function check(ok, message) {
  if (!ok) throw new Error(message)
}
export function location(dir, key, suffix = 'json') {
  check(/^[\p{L}\p{N}_:.-]+$/u.test(key) && !key.includes('..'), 'Invalid citation key ' + key)
  return path.join(dir, key + '.' + suffix)
}
export const load = file => JSON.parse(fs.readFileSync(file, 'utf8').replace(/^\uFEFF/, ''))
export function save(file, data) {
  fs.mkdirSync(path.dirname(file), {recursive:true})
  fs.writeFileSync(file + '.tmp', JSON.stringify(data, null, 1) + '\n')
  fs.renameSync(file + '.tmp', file)
}
export async function withArchive(callback) {
  const client = await connect()
  async function call(tool, args = {}) {
    const {error, value} = await client.call(tool, args)
    if (error || value?.error) {
      const reason = error || value
      throw Object.assign(new Error(tool + ': ' + JSON.stringify(reason).slice(0,2500)), {reason})
    }
    return value
  }
  try { return await callback(call) } finally { client.close() }
}

export async function cards(call, addresses, view = 'text') {
  if (!addresses.length) return []
  let reply
  if (addresses.length <= 100) {
    try { reply = await call('get_cards', {addresses, view}) }
    catch (e) {
      if (e.reason?.code !== 'read_limit' || addresses.length < 2) throw e
    }
  }
  if (!reply) {
    const m = Math.floor(addresses.length/2)
    return [...await cards(call, addresses.slice(0,m), view), ...await cards(call, addresses.slice(m), view)]
  }
  check(reply.complete && !reply.missing.length && reply.cards.length === addresses.length &&
    reply.cards.every((c,i)=>c.address === addresses[i]), 'Missing or reordered Cards ' + addresses[0])
  return reply.cards
}
export async function styleIds(call) {
  const {styles} = await call('list_card_styles', {workspace:'agent'})
  return names.map((name,i)=>{
    const found=styles.filter(s=>s.workspace==='agent' && s.name===name)
    check(found.length===1 && !!found[0].svg === !i, 'Check the existing agent style ' + name)
    return found[0].style_id
  })
}
export async function titles(call, tree) {
  const result = await call('export_titles',{tree})
  check(result.complete && result.titles.length === result.count && result.titles.every(c=>c.tree === tree), 'Incomplete title list ' + tree)
  return result.titles
}
export async function snapshot(call, key) {
  const list = await titles(call, key)
  const [root, anchor] = await cards(call, [key,key+'/1'], 'full')
  check(root.workspace==='agent' && root.literature_type==='economics' && anchor.workspace==='agent', 'Outside agent economics ' + key)
  return {key, root, anchor, list, existing:list.filter(isMethod).map(row=>row.address)}
}
export function documents(body) {
  return [...body.matchAll(/\[([^\]\n]+)\]\(scholar:(\d+)(?:#[^)]*)?\)/g)]
    .map(([,label,id])=>({label,id:Number(id)}))
}
export function exclusions(dir) {
  const file=path.join(dir,'exclude.json')
  if(!fs.existsSync(file)) return new Set()
  const keys=load(file)
  check(Array.isArray(keys) && keys.every(k=>typeof k==='string' && location(dir,k)) &&
    new Set(keys).size===keys.length, 'Expected distinct citation keys in exclude.json')
  return new Set(keys)
}
export function checkScope(dir, keys) {
  const blocked=exclusions(dir)
  for(const k of keys) check(!blocked.has(k),'Explicitly excluded citation key '+k)
}
export async function plan(call,dir) {
  const blocked=exclusions(dir)
  const {trees, archive_revision, archive_identity}=await call('list_trees',{zone:'literature'})
  const econ=trees.filter(t=>t.literature_type==='economics')
  const writable=econ.filter(t=>t.workspace==='agent' && !t.locked && !blocked.has(t.root))
  const skip=econ.filter(t=>!writable.includes(t))
  return {archive_revision,archive_identity,writable,skip,excluded:[...blocked]}
}

