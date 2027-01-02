// ORV-09/12. Real process boundary, private state file and a fresh ephemeral port.
import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { randomUUID } from 'node:crypto'
import { mkdtemp, rm } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { setTimeout as wait } from 'node:timers/promises'

export const exe = process.env.SIM_BINARY || './target/debug/orvion-simulator'

export async function fixture(t, firstBinary = exe) {
  const dir = await mkdtemp(join(tmpdir(), 'orvion-lab-'))
  let child, url
  const stop = async () => {
    if (child && child.exitCode === null && child.signalCode === null) {
      const done = once(child, 'exit')
      child.kill('SIGKILL')
      await done
    }
  }
  t.after(async () => {
    await stop()
    await rm(dir, { recursive: true, force: true })
  })
  async function boot(binary = exe) {
    child = spawn(binary, ['--port', '0', '--clock-ms', '120', '--state', join(dir, 'runs.json')], {
      stdio: ['ignore', 'pipe', 'inherit'],
    })
    url = await new Promise((resolve, reject) => {
      child.once('error', reject)
      child.once('exit', (code) => reject(new Error('Startup failed ' + code)))
      child.stdout.once('data', (line) => resolve(line.toString().trim() + 'api/network/'))
    })
  }
  const get = async (path = 'state') => {
    const response = await fetch(url + path)
    assert.equal(response.status, 200)
    return response.json()
  }
  const send = async (command, code = 200) => {
    const res = await fetch(url + 'commands', {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify(command),
    })
    assert.equal(res.status, code, res.status === code ? '' : await res.text())
    return res.json()
  }
  const command = (s, action, role = 'simulator') => ({
    workspace: s.workspace,
    run: s.run,
    version: s.version,
    requestId: randomUUID(),
    role,
    action,
  })
  const until = async (pred) => {
    for (let i = 0; i < 300; i++) {
      const s = await get()
      if (pred(s)) return s
      await wait(25)
    }
    throw new Error('Clock did not reach expected state')
  }
  await boot(firstBinary)
  const post = async (path, data, code = 200) => {
    const response = await fetch(url + path, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify(data),
    })
    assert.equal(response.status, code)
    return code === 422 ? response.text() : response.json()
  }
  const quote = (data, code) => post('quote', data, code)
  return { boot, stop, get, send, command, until, dir, quote, post }
}
