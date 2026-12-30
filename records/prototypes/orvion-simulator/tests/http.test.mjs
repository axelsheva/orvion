// Run after cargo build --locked and all three portable builds.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { randomUUID } from 'node:crypto'
import { setTimeout as delay } from 'node:timers/promises'

test(
  'B101 over HTTP, two subscribers, stale tabs, clock, download, disputed payout and reset',
  { timeout: 20000 },
  async (t) => {
    const exe = process.env.SIM_BINARY || './target/debug/orvion-simulator'
    const child = spawn(exe, ['--port', '0', '--tick-ms', '10'], { stdio: ['ignore', 'pipe', 'inherit'] })
    t.after(() => child.kill())
    const url = await new Promise((resolve, reject) => {
      child.once('error', reject)
      child.once('exit', (code) => reject(new Error('Server stopped ' + code)))
      child.stdout.once('data', (bytes) => resolve(bytes.toString().trim()))
    })
    assert.match(url, /^http:\/\/127\.0\.0\.1:\d+\/$/)
    const state = async () => (await fetch(url + 'api/state')).json()
    const send = (command, origin = url.slice(0, -1)) =>
      fetch(url + 'api/commands', {
        method: 'POST',
        headers: { origin, 'content-type': 'application/json' },
        body: JSON.stringify(command),
      })
    const request = (s, role, action) => ({
      role,
      action,
      requestId: randomUUID(),
      sessionId: s.sessionId,
      revision: s.revision,
    })
    const step = async (role, action) => {
      const response = await send(request(await state(), role, action))
      assert.equal(response.status, 200, action)
      return response.json()
    }
    const until = async (phase) => {
      for (let i = 0; i < 100; i++) {
        const s = await state()
        if (s.phase === phase) return s
        await delay(20)
      }
      assert.fail('Timeout ' + phase)
    }
    for (const [path, app] of [
      ['', 'simulator'],
      ['web', 'web'],
      ['desktop', 'desktop'],
      ['operator', 'operator'],
    ]) {
      const res = await fetch(url + path)
      assert.ok(res.ok, path)
      assert.ok((await res.text()).includes('data-orvion="' + app + '"'), app)
    }
    const read = async () => {
      const res = await fetch(url + 'api/events', { headers: { origin: 'tauri://localhost' } })
      assert.equal(res.headers.get('access-control-allow-origin'), 'tauri://localhost')
      const reader = res.body.pipeThrough(new TextDecoderStream()).getReader()
      t.after(() => reader.cancel())
      let buffer = ''
      return async () => {
        while (!buffer.includes('\n\n')) buffer += (await reader.read()).value
        const [first, ...rest] = buffer.split('\n\n')
        buffer = rest.join('\n\n')
        return JSON.parse(first.replace(/^data: */, ''))
      }
    }
    const web = await read(),
      desktop = await read()
    const s = await web()
    assert.deepEqual(await desktop(), s)
    assert.equal((await fetch(url + 'api/results/' + s.sessionId + '/frames.zip')).status, 409)
    const draft = request(s, 'web', 'create')
    assert.equal((await send(draft, 'https://example.invalid')).status, 403)
    assert.equal((await send({ ...draft, budget: 1 })).status, 422)
    const pair = await Promise.all([send(draft), send({ ...draft, requestId: 'race' })])
    assert.deepEqual(pair.map((r) => r.status).sort(), [200, 409])
    assert.equal((await web()).phase, 'approval')
    assert.equal((await desktop()).balance.reserved, 0)
    const approval = request(await state(), 'desktop', 'approve')
    assert.equal((await send({ ...approval, role: 'web' })).status, 409)
    const replies = await Promise.all(Array.from({ length: 40 }, () => send(approval)))
    assert.ok(replies.every((r) => r.ok))
    assert.equal((await state()).revision, 2)
    assert.equal((await desktop()).balance.available, 227800000)
    await step('operator', 'start')
    await until('checkpoint')
    await step('operator', 'disconnect')
    await step('operator', 'reassign')
    await step('operator', 'late')
    await until('review')
    const accepted = await step('web', 'verify')
    assert.equal(accepted.counts.accepted, 100)
    const path = url + 'api/results/' + s.sessionId + '/'
    assert.match(await (await fetch(path + '37')).text(), /Vega GPU \/ 2/)
    const archive = await fetch(path + 'frames.zip')
    assert.equal(archive.headers.get('content-type'), 'application/zip')
    assert.equal((await archive.bytes())[0], 80)
    await step('web', 'collect')
    await step('web', 'dispute')
    assert.equal((await step('web', 'settle')).balance.reserved, 150000)
    const done = await step('web', 'resolve')
    assert.equal(done.counts.paid, 100)
    assert.deepEqual(done.payouts, [5400000, 9600000])
    assert.deepEqual(
      done.ledger.map((entry) => entry.amount),
      [21000000, 14850000, 6000000, 150000],
    )
    assert.deepEqual(done.events.find((event) => event.action === 'late').rejection, {
      frame: 37,
      attempt: 1,
      node: 'atlas',
      reason: 'LEASE_EXPIRED',
    })
    assert.equal(done.balance.available, 233800000)
    assert.equal((await send(request(done, 'web', 'settle'))).status, 409)
    const idle = await step('simulator', 'reset')
    assert.equal(idle.phase, 'idle')
    assert.notEqual(s.sessionId, idle.sessionId)
    assert.equal((await fetch(path + 'frames.zip')).status, 409)
    assert.equal((await send(approval)).status, 409)
  },
)
