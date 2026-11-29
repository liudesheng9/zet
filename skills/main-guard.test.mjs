// node --test skills/main-guard.test.mjs
// Skill scripts run their CLI only under `if (import.meta.main)`. The installed
// C:\Users\<user>\.claude\skills\<skill> folders are junctions to E:\zet\skills\<skill>, and the old
// hand-made guards (path.resolve(argv[1]) against import.meta.url, or argv[1].endsWith(name)) were
// false through a junction: the checker printed nothing and exited 0, so it looked like a pass.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { spawnSync } from 'node:child_process'
import { fileURLToPath, pathToFileURL } from 'node:url'

const skills = path.dirname(fileURLToPath(import.meta.url))
const real = path.join(skills, 'zt-model-settings', 'scripts', 'check-settings.mjs')
const usage = /usage: node check-settings\.mjs/

function withJunction(fn) {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'zt-main-guard-'))
  try {
    const link = path.join(tmp, 'zt-model-settings')
    fs.symlinkSync(path.join(skills, 'zt-model-settings'), link, 'junction')
    fn(path.join(link, 'scripts', 'check-settings.mjs'))
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true })
  }
}

function runs(args) {
  const r = spawnSync(process.execPath, args, { encoding: 'utf8' })
  assert.equal(r.status, 2, `${args.join(' ')}: exit ${r.status}`)
  assert.match(r.stderr, usage, args.join(' '))
}

test('the CLI runs by its real path and through a junction', () => {
  runs([real])
  withJunction(p => {
    runs([p])
    runs(['--preserve-symlinks-main', p])
  })
})

test('importing the script never runs its CLI', () => {
  const code = `await import(${JSON.stringify(pathToFileURL(real).href)})`
  const r = spawnSync(process.execPath, ['--input-type=module', '-e', code, 'not-a-path'], { encoding: 'utf8' })
  assert.equal(r.status, 0, r.stderr)
  assert.doesNotMatch(r.stderr, usage)
})
