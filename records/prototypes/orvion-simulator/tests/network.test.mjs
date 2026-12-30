// ORV-09/12. Real process boundary, private state file and a fresh ephemeral port.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { randomUUID } from 'node:crypto'
import { mkdtemp, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { setTimeout as wait } from 'node:timers/promises'

const exe = process.env.SIM_BINARY || './target/debug/orvion-simulator'

async function fixture(t) {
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
  async function boot() {
    child = spawn(exe, ['--port', '0', '--clock-ms', '120', '--state', join(dir, 'runs.json')], {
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
  await boot()
  return { boot, stop, get, send, command, until, dir }
}

test(
  'control run survives a process kill and matches an uninterrupted run exactly',
  { timeout: 40000 },
  async (t) => {
    const { get, stop, boot, command, send, until, dir } = await fixture(t)
    const catalog = await get('catalog')
    const plan = catalog.find((p) => p.scenario === 'control')
    let s = await send(command(await get(), { type: 'run', plan, play: false }))
    s = await send(command(s, { type: 'speed', speed: 10 }))
    await send(command(s, { type: 'play' }))
    s = await until((s) => s.net.time >= 10)
    assert.equal(s.net.nodes.filter((n) => !n.online).length, 30)
    assert.ok(s.summary.balance.reserved > 0 && s.net.nodes.some((n) => n.active))
    await stop()
    await boot()
    const restored = await get()
    assert.equal(restored.playing, false)
    assert.equal(restored.run, s.run)
    assert.ok(restored.net.time >= s.net.time && restored.summary.balance.reserved > 0)
    s = await send(command(restored, { type: 'speed', speed: 100 }))
    await send(command(s, { type: 'play' }))
    s = await until((s) => s.summary.complete)
    const first = await get('report/' + s.run)
    const next = await send(command(s, { type: 'run', plan, play: true }))
    const final = await until((s) => s.summary.complete)
    const second = await get('report/' + next.run)
    // The report is a replay. Check each live state against that independent reconstruction.
    assert.deepEqual(s.net, first.net)
    assert.deepEqual(final.net, second.net)
    assert.deepEqual(s.summary.balance, first.balance)
    assert.deepEqual(final.summary.balance, second.balance)
    assert.deepEqual(s.recent, first.events.slice(-60))
    assert.deepEqual(final.recent, second.events.slice(-60))
    assert.deepEqual(first.events, second.events)
    assert.deepEqual(first.balance, second.balance)
    assert.deepEqual(first.net, second.net)
    assert.deepEqual(first.frames, second.frames)
    assert.equal(first.events.filter((e) => e.kind === 'duplicate').length, 500)
    assert.equal(first.net.stats.peak_offline, 30)
    assert.equal(first.net.stats.paid, 10_000)
    const paid = new Set(),
      leases = new Map()
    let available = first.balance.initial,
      reserved = 0,
      earned = 0
    for (const e of first.events) {
      const key = e.job + '-' + e.frame
      if (e.kind === 'lease') leases.set(key, e)
      if (e.kind === 'payment') {
        assert.ok(!paid.has(key))
        const lease = leases.get(key)
        assert.ok(lease && e.amount === lease.amount && e.node === lease.node && e.attempt === lease.attempt)
        paid.add(key)
        earned += e.amount
        reserved -= e.amount
      }
      if (e.kind === 'reserve') {
        available -= e.amount
        reserved += e.amount
      }
      if (['refund', 'closed'].includes(e.kind)) {
        available += e.amount
        reserved -= e.amount
      }
      assert.ok(available >= 0 && reserved >= 0 && available + reserved + earned === first.balance.initial)
    }
    assert.equal(paid.size, 10000)
    assert.equal(reserved, 0)
    assert.equal(earned, first.balance.paid)
    assert.equal(available, first.balance.available)
    assert.equal(final.history[0].id, s.run)
    const trace = join(dir, 'input.json')
    await writeFile(trace, JSON.stringify(first))
    const replay = spawn(exe, ['--replay', trace], { stdio: ['ignore', 'pipe', 'inherit'] })
    let output = ''
    replay.stdout.on('data', (b) => (output += b))
    assert.equal((await once(replay, 'exit'))[0], 0)
    assert.deepEqual(JSON.parse(output).balance, first.balance)
    console.log(
      JSON.stringify({
        restartAt: restored.net.time,
        elapsed: first.net.time,
        events: first.events.length,
        ...first.net.stats,
        ...first.balance,
      }),
    )
  },
)

test(
  'manual approvals survive restart, stale updates and cross-client races',
  { timeout: 20000 },
  async (t) => {
    const { boot, stop, send, get, command } = await fixture(t)
    const plan = { ...(await get('catalog'))[0], orders: 0 }
    let snap = await send(command(await get(), { type: 'run', plan, play: false }))
    const draft = {
      title: 'Другая сцена',
      customer: 1,
      count: 7,
      resolution: 1080,
      vram: 12,
      limit: 200000,
      budget: 1400000,
      deadline: 130,
      lease: 18,
      reviewPct: 35,
    }
    const make = { type: 'edit', edit: { type: 'create', draft } }
    await send(command(snap, make, 'desktop'), 409)
    await send(
      command(snap, { ...make, edit: { type: 'create', draft: { ...draft, count: 0 } } }, 'web'),
      409,
    )
    const order = command(snap, make, 'web')
    snap = await send(order)
    const stale = command(snap, make, 'web')
    const request = { type: 'edit', edit: { type: 'approve', job: 1 } }
    await send(command(snap, request, 'operator'), 409)
    const approval = command(snap, request, 'desktop')
    const results = await Promise.all(Array.from({ length: 15 }, () => send(approval)))
    for (const r of results) assert.equal(r.summary.balance.reserved, 1400000)
    await stop()
    await boot()
    const fresh = await get()
    await send(approval)
    await send(stale, 409)
    await send({ ...approval, action: make }, 409)
    await send(command(fresh, request, 'desktop'), 409)
    assert.deepEqual(await get(), fresh)
    const next = await send(command(fresh, make, 'web'))
    const declined = await send(command(next, { type: 'edit', edit: { type: 'decline', job: 2 } }, 'desktop'))
    assert.equal(declined.net.orders[1].state, 'declined')
    assert.deepEqual(declined.summary.balance, fresh.summary.balance)
    assert.equal(declined.summary.frames, 14)
    assert.equal(declined.summary.excludedFrames, 7)
    const log = await get('report/' + snap.run)
    assert.equal(log.events.filter((e) => e.kind === 'reserve').length, 1)
    const branch = await send(command(declined, { type: 'branch', source: snap.run, time: 0 }))
    await send(approval, 409)
    assert.notEqual(branch.run, snap.run)
    assert.deepEqual((await get('report/' + snap.run)).events, log.events)
  },
)
