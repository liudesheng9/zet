// Step 3. Map every image of the source to an artifact in the archive's store; import the missing ones.
// usage: node artifacts.mjs <key> [--work <dir>] [--import]   (reads config.json, pairs.json; writes artifacts.json)
import fs from 'node:fs'
import path from 'node:path'
import { args, connect, read, write } from './lib.mjs'

const { work, flags } = args('usage: node artifacts.mjs <key> [--work <dir>] [--import]')
const config = read(work, 'config.json')
const pairs = read(work, 'pairs.json')
const store = path.join(path.dirname(process.env.ZT_ARCHIVE_DB || 'D:/zt/zt.sqlite3'), 'artifacts')
const map = {}
for (const f of fs.readdirSync(store).filter((f) => f.endsWith('.json'))) {
  const j = JSON.parse(fs.readFileSync(path.join(store, f), 'utf8'))
  if (j.source && j.source.file_id === config.sourceId && j.source.path) map[j.source.path.split('/').pop()] = j.sha256
}
// figures (img items) and glyph images inside the text
const inline = pairs.flatMap((p) => [...`${p.en || ''}\n${p.zhText || ''}`.matchAll(/!\[[^\]]*\]\(([^)\s]+)\)/g)].map((m) => m[1]))
const imgs = [...new Set([...pairs.filter((p) => p.t === 'img').map((p) => p.path), ...inline])]
const missing = imgs.filter((p) => !map[p.split('/').pop()])
console.log(JSON.stringify({ images: imgs.length, known: imgs.length - missing.length, missing: missing.length }))
if (missing.length && flags.has('--import')) {
  const z = await connect()
  for (const p of missing) {
    const r = await z.call('scholar_archive_artifact', { file_id: config.sourceId, path: path.posix.normalize(`${config.archiveDir}/${p}`) }) // `Aligned/../Assets/…` is refused unless normalized
    if (r.value?.sha256) map[p.split('/').pop()] = r.value.sha256
    else console.log('import failed', p, JSON.stringify(r).slice(0, 200))
  }
  z.close()
}
write(work, 'artifacts.json', map)
console.log(JSON.stringify({ mapped: imgs.filter((p) => map[p.split('/').pop()]).length, of: imgs.length }))
