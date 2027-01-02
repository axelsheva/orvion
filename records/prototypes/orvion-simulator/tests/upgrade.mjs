// Run against two packaged versions. No user state or fixed port.
import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { mkdtemp, readFile, copyFile, rm } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { randomUUID } from 'node:crypto'
const [older, current, format = '2'] = process.argv.slice(2)
assert.ok(older && current, 'Pass paths to the prior and current binaries')
const temp = await mkdtemp(join(tmpdir(), 'orvion-copy-'))
const path = join(temp, 'live.json')
let child, url
async function boot(exe, file) {
  child = spawn(exe, ['--port', '0', '--state', file], { stdio: ['ignore', 'pipe', 'inherit'] })
  url = await new Promise((resolve, reject) => {
    child.once('error', reject)
    child.once('exit', () => reject(new Error('Could not reopen the copied state')))
    child.stdout.once('data', (line) => resolve(line.toString().trim() + 'api/network/'))
  })
  return get('state')
}
async function stop() {
  if (!child || child.exitCode !== null || child.signalCode !== null) return
  const done = once(child, 'exit')
  child.kill('SIGKILL')
  await done
}
async function get(key) {
  const r = await fetch(url + key)
  assert.ok(r.ok, key)
  return r.json()
}
async function act(s, action, requestId = randomUUID()) {
  const r = await fetch(url + 'commands', {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({
      workspace: s.workspace,
      run: s.run,
      version: s.version,
      role: 'simulator',
      action,
      requestId,
    }),
  })
  assert.equal(r.status, 200)
  return r.json()
}
try {
  const old = await act(await boot(older, path), { type: 'step' })
  const original = await get('report/' + old.run)
  await stop()
  const before = await readFile(path)
  assert.equal(JSON.parse(before).format, Number(format))
  const imported = await boot(current, path)
  assert.deepEqual(imported.summary, old.summary)
  assert.deepEqual(await readFile(path), before)
  await stop()
  const first = await boot(current, path)
  const request = { type: 'compare', spec: (await get('market')).presets[0] }
  const id = randomUUID()
  await act(first, request, id)
  await stop()
  const backup = path + '.v' + format + '.bak'
  assert.deepEqual(await readFile(backup), before)
  assert.equal(JSON.parse(await readFile(path)).format, 5)
  await boot(current, path)
  await act(first, request, id)
  assert.equal((await get('studies')).length, 1)
  assert.deepEqual((await get('report/' + old.run)).events, original.events)
  await stop()
  const copy = join(temp, 'restore.json')
  await copyFile(backup, copy)
  assert.deepEqual(await boot(older, copy), old)
  assert.deepEqual(await get('report/' + old.run), original)
  console.log('VERSION_RESTORE_OK', old.net.time, original.events.length)
} finally {
  await stop()
  await rm(temp, { recursive: true, force: true })
}
