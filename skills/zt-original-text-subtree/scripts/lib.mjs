// Shared helpers of the zt-original-text-subtree scripts: the work folder, a stdio client for
// `zt mcp`, read-only access to the live archive, and the text helpers every step uses.
import fs from 'node:fs'
import path from 'node:path'
import { spawn } from 'node:child_process'

export const ARCHIVE_DB = process.env.ZT_ARCHIVE_DB || 'D:/zt/zt.sqlite3'
export const DIGEST_ROOT = process.env.ZT_DIGEST_ROOT || 'D:/zt-digest'

/** Parse `<key> [--work <dir>] [flags]`; the default work folder is D:/zt-digest/<key>/subtree-original. */
export function args(usage) {
  const argv = process.argv.slice(2)
  const key = argv.find((a, i) => !a.startsWith('--') && !(argv[i - 1] || '').startsWith('--work'))
  if (!key) { console.error(usage); process.exit(2) }
  const w = argv.indexOf('--work')
  const work = w >= 0 ? argv[w + 1] : path.join(DIGEST_ROOT, key, 'subtree-original')
  fs.mkdirSync(work, { recursive: true })
  const flags = new Set(argv.filter((a) => a.startsWith('--') && a !== '--work'))
  return { key, work, flags }
}

export const file = (work, name) => path.join(work, name)
export const has = (work, name) => fs.existsSync(file(work, name))
export const read = (work, name) => JSON.parse(fs.readFileSync(file(work, name), 'utf8'))
export const write = (work, name, value) => fs.writeFileSync(file(work, name), JSON.stringify(value, null, 1))

/** The live archive, read only (WAL mode: reads see committed writes of the running service). */
export async function db() {
  const { DatabaseSync } = await import('node:sqlite')
  return new DatabaseSync(ARCHIVE_DB, { readOnly: true })
}

/** One `zt mcp` process; `call(tool, args)` resolves to {value} or {error}. */
export async function connect() {
  const proc = spawn(process.env.ZT_EXE || 'zt', ['mcp'], { stdio: ['pipe', 'pipe', 'inherit'] })
  let buf = ''
  const waiting = new Map()
  let next = 1
  proc.stdout.setEncoding('utf8')
  proc.stdout.on('data', (d) => {
    buf += d
    let i
    while ((i = buf.indexOf('\n')) >= 0) {
      const line = buf.slice(0, i).trim()
      buf = buf.slice(i + 1)
      if (!line) continue
      const msg = JSON.parse(line)
      if (msg.id && waiting.has(msg.id)) { waiting.get(msg.id)(msg); waiting.delete(msg.id) }
    }
  })
  const rpc = (method, params) => new Promise((res) => {
    const id = next++
    waiting.set(id, res)
    proc.stdin.write(JSON.stringify({ jsonrpc: '2.0', id, method, params }) + '\n')
  })
  await rpc('initialize', { protocolVersion: '2024-11-05', capabilities: {}, clientInfo: { name: 'zt-original-text-subtree', version: '1' } })
  proc.stdin.write(JSON.stringify({ jsonrpc: '2.0', method: 'notifications/initialized' }) + '\n')
  async function call(name, a) {
    const msg = await rpc('tools/call', { name, arguments: a })
    if (msg.error) return { error: msg.error }
    const text = (msg.result?.content || []).map((c) => c.text).join('')
    let value
    try { value = JSON.parse(text) } catch { value = text }
    if (msg.result?.isError) return { error: value }
    return { value }
  }
  return { call, close: () => proc.stdin.end() }
}

// ---------- text ----------
export const cjk = (s) => (s.match(/[\u3400-\u9fff\uff00-\uffef\u3000-\u303f]/g) || []).length
/** Chinese text. A one-character Chinese heading (油) counts too. */
// a numbered note line whose text opens in Chinese (`97 见 Burton, Qurʾānic Exegesis, 46.`) is the Chinese twin
export const isZh = (s) => cjk(s) >= 2 || (cjk(s) === 1 && s.replace(/[\s#*]/g, '').length <= 2) || /^\s*\d{1,3}\\?\.?\s+\p{Script=Han}/u.test(s)
export const clip = (s, n) => { s = s.replace(/\s+/g, ' ').trim(); return [...s].length > n ? [...s].slice(0, n).join('') + '…' : s }
/** Text without note marks, HTML tags, escapes and math dollars: for titles and matching. */
export const plain = (s) => s.replace(/!\[[^\]]*\]\([^)]*\)/g, '').replace(/\$\s*\^\s*\{[^}]*\}\s*\$/g, '').replace(/\^\{[^}]*\}/g, '').replace(/[¹²³⁴⁵⁶⁷⁸⁹⁰]/g, '').replace(/<[^>]+>/g, ' ').replace(/\\([\[\]])/g, '$1').replace(/\$/g, '')
/** Character bigrams of a text without spaces, punctuation and symbols. */
export const grams = (s) => { const t = s.normalize('NFKC').replace(/[\s\p{P}\p{S}]/gu, '').toLowerCase(); const g = new Set(); for (let i = 0; i + 1 < t.length; i++) g.add(t.slice(i, i + 2)); return g }
/** Share of `of`'s bigrams that occur in `inside`. */
export const cover = (of, inside) => { if (!of.size) return 0; let hit = 0; for (const g of of) if (inside.has(g)) hit++; return hit / of.size }
/** A Card's own prose: no title, Links, images, 来源 line, relation lines or reverse links. */
export const prose = (text) => text.replace(/<!-- zt:reverse-links -->[\s\S]*/, '').replace(/^# .*$/m, '')
  .replace(/\[\[([^\]@]*?)@[^\]]*\]\]/g, '$1').replace(/\[\[[^\]]*\]\]/g, '').replace(/!\[[^\]]*\]\([^)]*\)/g, '')
  .split('\n').filter((l) => !/^来源[：:]/.test(l) && !/^(承接|另见|例示|对照|参见|呼应|补充|延伸)/.test(l)).join('\n')
/** Chinese numerals for small counts (三种索引). */
export const zhNum = (n) => ['零', '一', '两', '三', '四', '五', '六', '七', '八', '九', '十'][n] ?? String(n)
