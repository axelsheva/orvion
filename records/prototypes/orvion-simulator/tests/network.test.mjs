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
  const post = async (path, data, code = 200) => {
    const response = await fetch(url + path, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify(data),
    })
    assert.equal(response.status, code)
    return response.json()
  }
  const quote = (data, code) => post('quote', data, code)
  return { boot, stop, get, send, command, until, dir, quote, post }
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
test('first job: reserve consent, a blocked bid, duplicate requests and two process restarts', async (t) => {
  const { get, boot, stop, send, command, until, post } = await fixture(t)
  const initial = await get()
  const example = command(initial, { type: 'firstJob', example: true })
  await send({ ...example, role: 'operator' }, 409)
  const original = await send(example)
  const node = original.net.nodes.at(-1)
  assert.equal(node.access.lost, 100)
  assert.equal(node.access.leases, 0)
  const { job, frame, attempt } = node.access.lastLoss.point
  const last = await get('auction/' + [original.run, job, frame, attempt].join('/'))
  assert.equal(last.winner, node.access.lastLoss.winner.node)
  assert.deepEqual(
    last.bids.find((b) => b.node === node.id),
    node.access.lastLoss.bid,
  )
  const reoffer = command(original, { type: 'reoffer', job, strategy: 'entry' })
  await send({ ...reoffer, role: 'desktop' }, 409)
  const branch = await send(reoffer)
  assert.equal(branch.run, original.run + 1)
  assert.equal(branch.net.orders[0].state, 'approval')
  assert.equal(branch.summary.balance.reserved, 0)
  assert.deepEqual(await send(reoffer), branch)
  await stop()
  await boot()
  assert.deepEqual(await get(), branch)
  const approval = command(branch, { type: 'edit', edit: { type: 'approve', job } }, 'desktop')
  await send({ ...approval, role: 'simulator' }, 409)
  const approved = await send(approval)
  assert.equal(approved.net.nodes.at(-1).active.frame, 1)
  assert.equal(approved.net.nodes.at(-1).active.samplePct, 100)
  const accelerated = await send(command(approved, { type: 'speed', speed: 100 }))
  await send(command(accelerated, { type: 'play' }))
  const paid = await until((s) => s.net.orders[0].state === 'paid')
  assert.equal(paid.summary.balance.reserved, 0)
  assert.equal(paid.net.nodes.at(-1).earned, 100000)
  assert.equal(paid.net.nodes.at(-1).paid, 1)
  await stop()
  await boot()
  assert.deepEqual((await send(approval)).net, paid.net)
  assert.deepEqual((await get('report/' + original.run)).net, original.net)

  const { gpu, plan } = await get('access')
  const empty = await send(command(paid, { type: 'firstJob', example: false }))
  const connect = command(empty, { type: 'edit', edit: { type: 'connect', machine: gpu } }, 'desktop')
  await send({ ...connect, role: 'operator' }, 409)
  const next = await send(connect)
  assert.ok(!next.net.nodes.at(-1).online)
  const draft = {
    title: 'No offers',
    customer: 1,
    count: 1,
    resolution: 1080,
    vram: 8,
    limit: 50000,
    budget: 58000,
    lease: 30,
    deadline: 45,
    reviewPct: 10,
  }
  const terms = plan.market.terms
  const q = await post('quote', { run: next.run, draft, terms })
  assert.equal(q.winner, null)
  const created = await send(command(next, { type: 'edit', edit: { type: 'buy', draft, terms } }, 'web'))
  const blocked = await send(command(created, { type: 'edit', edit: { type: 'approve', job: 1 } }, 'desktop'))
  assert.deepEqual(blocked.offerGaps, [{ job: 1, frame: 1 }])
  const pending = await get('auction/' + blocked.run + '/1/1/0')
  assert.equal(pending.bids[0].reason, 'PRICE')
  assert.ok(pending.waiting)
  assert.equal(blocked.net.nodes[0].access.lost, 0)
  await send(command(blocked, { type: 'play' }))
  const closed = await until((s) => s.net.orders[0].state === 'closed')
  assert.equal(closed.summary.balance.reserved, 0)
  assert.equal(closed.summary.balance.returned, draft.budget)
  const frozen = await get('auction/' + closed.run + '/1/1/0')
  assert.deepEqual(frozen.bids, pending.bids)
  assert.ok(!frozen.waiting && !frozen.winner)
})

test('access history, saved parents, rate preview and model limits survive a process restart', async (t) => {
  const { get, stop, boot, post, send, command } = await fixture(t)
  const { example, probes, scenarios, control, trust } = await get('access')
  const input = { rules: trust, terms: control.plan.market.terms, rate: 100000, reviewPct: 10 }
  const samples = await post('trust', input)
  assert.equal(samples.length, 21)
  assert.deepEqual(samples[0].adaptive, samples[4].value)
  assert.equal(samples[0].samplePct, 100)
  assert.equal(samples[10].samplePct, 50)
  await post('trust', { ...input, rules: { ...trust, initialOk: 10 } }, 409)
  await post('trust', { ...input, rate: 0 }, 409)
  assert.equal(probes.length + scenarios.length, 8)
  const baseline = await get()
  let state = baseline
  const save = (spec, source, code) => send(command(state, { type: 'research', spec, source }), code)
  await send(command(state, { type: 'research', spec: probes[0].research }, 'web'), 409)
  await save(probes[0].research, 23, 409)
  await save({ policies: { study: control, seeds: 2, trust } }, null, 409)
  assert.deepEqual(await get('research'), [])
  for (const entry of [example, ...probes]) {
    state = await save(entry.research)
    const [item] = await get('research')
    assert.deepEqual(item, { ...entry, id: state.researchId, parent: null })
  }
  for (let n = 0; n < 9; n++) state = await save(probes[0].research, 1)
  const saved = await get('research')
  assert.equal(saved.length, 12)
  assert.equal(saved[0].parent, 1)
  assert.equal(saved.at(-1).id, 1)
  assert.ok(!saved.some((r) => r.id === 2))
  await save(probes[0].research, 2, 409)
  assert.deepEqual(state.net, baseline.net)
  await stop()
  await boot()
  assert.deepEqual(await get('research'), saved)
  assert.deepEqual((await get()).net, baseline.net)
})

test('Admission Lab keeps a funded job across restart and separates roles and previews', async (t) => {
  const { stop, boot, get, post, send, command, until } = await fixture(t)
  const { spec } = await post('admission', { order: 1 })
  const original = await get()
  const prepare = command(original, { type: 'admission', spec, example: false })
  await send({ ...prepare, role: 'operator' }, 409)
  await send(command(original, { type: 'edit', edit: { type: 'prepareAdmission', spec } }), 409)
  let s = await send(prepare)
  const edit = (edit, role) => command(s, { type: 'edit', edit }, role)
  const old = edit({ type: 'labConnect' }, 'desktop')
  for (const role of ['simulator', 'operator', 'web']) await send({ ...old, role }, 409)
  s = await send(old)
  s = await send(edit({ type: 'labTest' }, 'desktop'))
  const stale = edit({ type: 'labBid', rate: 105000 }, 'operator')
  await send(edit({ type: 'labBid', rate: 100000 }, 'web'), 409)
  s = await send(edit({ type: 'labBid', rate: 109000 }, 'operator'))
  await send(stale, 409)
  const terms = { type: 'labOrder', rule: 'hybrid', risk: 9000 }
  await send(edit(terms, 'desktop'), 409)
  s = await send(edit(terms, 'web'))
  const request = edit({ type: 'approve', job: 1 }, 'desktop')
  await send({ ...request, role: 'operator' }, 409)
  s = await send(request)
  await send(edit({ type: 'toggle', node: 1, enabled: false }, 'operator'), 409)
  assert.equal(s.net.orders[0].reserved + s.net.admission.riskUsed, s.net.orders[0].budget)
  s = await send(command(s, { type: 'nextLease' }))
  const prefix = await get('report/' + s.run)
  await stop()
  await boot()
  assert.deepEqual(await get(), s)
  assert.deepEqual(await get('report/' + s.run), prefix)
  assert.deepEqual(await send(request), s)
  await send({ ...request, action: { type: 'edit', edit: { type: 'decline', job: 1 } } }, 409)
  const preview = await post('admission', { spec: s.net.admission.spec, order: 1 })
  await post('admission', { spec: { ...spec, version: 2 }, order: 1 }, 409)
  assert.deepEqual(await get(), s)
  s = await send(command(s, { type: 'speed', speed: 100 }))
  await send(command(s, { type: 'play' }))
  s = await until((current) => current.summary.complete)
  const b = s.summary.balance
  assert.equal(s.net.stats.paid, 100)
  assert.equal(b.paid, preview.trial.stats.payments)
  assert.equal(b.charges, preview.trial.stats.charges)
  assert.equal(b.returned, preview.trial.stats.returned)
  assert.ok(!b.reserved && s.summary.balanced && s.net.admission.riskUsed <= 9000)
  const end = await get('report/' + s.run)
  const copied = await send(command(s, { type: 'repeat', source: s.run }))
  assert.deepEqual((await get('report/' + copied.run)).events, end.events)
  assert.deepEqual(copied.summary.balance, b)
})

test('four shared views can refresh together after an offer changes', { timeout: 18000 }, async (t) => {
  const { get, post } = await fixture(t)
  const prior = await get()
  const { spec } = await post('admission', { order: 1 })
  const updated = { ...spec, bid: 103000, empty: 2000 }
  const views = await Promise.all(
    Array.from({ length: 4 }, () => post('admission', { order: 1, spec: updated })),
  )
  for (const view of views) {
    assert.deepEqual(view.spec, updated)
    assert.deepEqual(view.outcomes, views[0].outcomes)
    assert.deepEqual(view.comparison, views[0].comparison)
  }
  assert.deepEqual(await get(), prior)
})
