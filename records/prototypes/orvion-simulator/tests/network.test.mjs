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
  const quote = async (data, code = 200) => {
    const response = await fetch(url + 'quote', {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify(data),
    })
    assert.equal(response.status, code)
    return response.json()
  }
  return { boot, stop, get, send, command, until, dir, quote }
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

test('market quotes, bids, reviews and mock reserves survive process death', async (t) => {
  const { boot, stop, get, send, command, quote } = await fixture(t)
  const { demo } = await get('market')
  const plan = {
    ...(await get('catalog'))[0],
    orders: 0,
    market: { ...demo, novices: 0, invalid: 0, unstable: 0 },
    duplicates: 100,
  }
  let s = await send(command(await get(), { type: 'run', plan, play: false }))
  const draft = {
    title: 'Ракурс',
    customer: 1,
    count: 1,
    resolution: 1080,
    vram: 8,
    limit: 200000,
    budget: 208000,
    deadline: 180,
    lease: 12,
    reviewPct: 100,
  }
  const terms = { ...demo.terms, strategy: 'price' }
  const edit = (value, role = 'simulator', base = s) => command(base, { type: 'edit', edit: value }, role)
  const { run } = s
  const proposed = await quote({ run, draft, terms })
  assert.equal(proposed.minimum, draft.budget)
  await quote({ run, draft: { ...draft, budget: 200000 }, terms }, 409)
  const order = edit({ type: 'buy', draft, terms }, 'web')
  await send({ ...order, role: 'desktop' }, 409)
  s = await send(order)
  const approve = edit({ type: 'approve', job: 1 }, 'desktop')
  s = await send(approve)
  const { winner, bids } = await get('auction/' + run + '/1/1/1')
  assert.equal(winner, proposed.winner)
  assert.equal(s.summary.balance.reserved, 208000)
  const { name, kind, profile, gpu, vram, cores, ram, disk, mbps, latency, seconds } = s.net.nodes[winner - 1]
  s = await send(
    edit(
      {
        type: 'update',
        node: winner,
        machine: { name, kind, profile, gpu, vram, cores, ram, disk, mbps, latency, seconds, rate: 5000 },
      },
      'operator',
    ),
  )
  assert.equal(s.net.nodes[winner - 1].active.rate, bids[winner - 1].rate)
  for (let i = 0; i < seconds; i++) s = await send(command(s, { type: 'step' }))
  const review = (await get('cases/' + run + '/pending/0')).rows[0]
  assert.equal(review.job, 1)
  assert.equal(review.costs.checks, terms.check)
  await send(edit({ type: 'challenge', id: 1 }, 'operator'), 409)
  s = await send(edit({ type: 'challenge', id: 1 }, 'web'))
  const rule = edit({ type: 'rule', id: 1, ruling: 'accept' })
  await stop()
  await boot()
  assert.deepEqual(await get(), s)
  assert.equal((await get('cases/' + run + '/active/0')).pending, 1)
  await send({ ...rule, role: 'operator' }, 409)
  s = await send(rule)
  const price = bids[winner - 1].rate
  const b = s.summary.balance
  assert.equal(b.reserved, 0)
  assert.equal(b.charges, 8000)
  assert.equal(b.paid, price)
  assert.equal(b.returned, 200000 - price)
  assert.equal(b.initial, b.available + b.paid + b.charges)
  assert.deepEqual(await send(rule), s)
  assert.deepEqual(await send(approve), s)
  await send(edit({ type: 'rule', id: 1, ruling: 'reject' }), 409)
  const r = await get('report/' + run)
  assert.equal(r.events.filter((e) => e.kind === 'payment').length, 1)
  assert.equal(r.events.filter((e) => e.kind === 'duplicate').length, 1)
  assert.deepEqual(r.cases[0].costs, { checks: 2000, panels: 5000, fees: 1000 })
  assert.deepEqual((await get('auction/' + run + '/1/1/1')).bids, bids)
  assert.deepEqual(r.net, s.net)
  const repeat = await send(command(s, { type: 'repeat', source: run }))
  assert.deepEqual(repeat.net, s.net)
  assert.deepEqual((await get('report/' + repeat.run)).events, r.events)
})

test('batch results persist, branch on the same seed, replay and retain the original', async (t) => {
  const { get, send, command, boot, stop, dir } = await fixture(t)
  const { presets } = await get('market')
  assert.equal(presets.length, 10)
  const before = await get()
  const spec = presets[0]
  const start = command(before, { type: 'compare', spec, source: null })
  await send({ ...start, role: 'web' }, 409)
  const one = await send(start)
  assert.equal(one.studyId, 1)
  assert.deepEqual(one.net, before.net)
  const [first] = await get('studies')
  assert.equal(first.rows.length, 3)
  assert.equal(first.id, 1)
  assert.deepEqual(first.study, spec)
  const same = await send(start)
  assert.equal(same.studyId, 1)
  await send(command(one, { type: 'compare', spec, source: 99 }), 409)
  await send(command(one, { type: 'compare', spec: { ...spec, hourly: 0 }, source: 1 }), 409)
  const two = await send(command(one, { type: 'compare', spec, source: 1 }))
  const three = await send(command(two, { type: 'compare', spec: { ...spec, shock: 300 }, source: 1 }))
  await stop()
  await boot()
  assert.deepEqual(await get(), three)
  const [changed, again, source] = await get('studies')
  assert.deepEqual(again.rows, source.rows)
  assert.deepEqual(source, first)
  assert.equal(changed.parent, source.id)
  assert.ok(changed.rows[0].powerCost > source.rows[0].powerCost)
  const path = join(dir, 'study.json')
  await writeFile(path, JSON.stringify(changed))
  const replay = spawn(exe, ['--replay', path])
  let text = ''
  replay.stdout.on('data', (part) => {
    text += part
  })
  assert.equal((await once(replay, 'close'))[0], 0)
  const { id, parent, ...expected } = changed
  assert.deepEqual(JSON.parse(text), expected)
})
