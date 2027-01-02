import { test } from 'node:test'
import assert from 'node:assert/strict'
import { randomUUID } from 'node:crypto'
import { readFile, writeFile, copyFile, link as hardLink } from 'node:fs/promises'
import { join } from 'node:path'
import { execFileSync } from 'node:child_process'
import { exe, fixture } from './network-fixture.mjs'

const start = { kind: 'launch', model: 'lyra', seed: 42 }
const choice = { sample: 'brief', mode: 'encrypted' }
const bad = { ...choice, sample: 'broken' }
const approve = (ticket, source = choice, skipTrial = false) => ({
  type: 'decide',
  ticket,
  accept: true,
  consent: { choice: source, skipTrial, confirmed: true },
})

async function connect(api) {
  const raw = (role, action, code = 200) => api.post('panel', { role, client: 'web-test', action }, code)
  const web = (action, code) => raw('web', action, code)
  const status = () => web({ type: 'status' })
  const { code } = await raw('desktop', { type: 'issue' })
  await web({ type: 'pair', code })
  const call = async (action, role = 'web', http = 200, stamp) => {
    const { workspace, run, serial } = stamp || (await status())
    return raw(role, { ...action, workspace, run, serial }, http)
  }
  const draft = async (terms = start, http = 200) => {
    const s = await status()
    const quote = await call({ type: 'inferenceQuote', terms })
    return call({ type: 'inferencePropose', quote, intent: randomUUID() }, 'web', http, s)
  }
  const step = async (kind, http = 200, order = 1) => {
    const s = await status()
    return call(
      { type: 'inferenceStep', order, epoch: s.data.inference.epoch, event: { kind } },
      'web',
      http,
      s,
    )
  }
  const trial = (ticket, choice, http = 200) =>
    call({ type: 'inferenceTrial', ticket, choice }, 'desktop', http)
  return { status, raw, call, draft, step, trial }
}

test('the trial belongs to one Desktop draft, a failed trial cannot be bypassed, and review costs zero', async (t) => {
  const api = await fixture(t)
  const { status, call, draft, trial, raw } = await connect(api)
  const s = await status()
  assert.equal(s.inferenceVersion, 1)
  const initial = s.data.account.available
  const q = await call({ type: 'inferenceQuote', terms: start })
  assert.equal(q.amount, 10_000_000)
  assert.equal(q.epoch, 0)
  await call({ type: 'inferenceQuote', terms: { ...start, seed: 0 } }, 'web', 409)
  const { pending: p } = await draft()
  await draft(start, 409)
  await call(
    { type: 'storagePropose', terms: { kind: 'place', intervals: 2 }, epoch: 0, intent: randomUUID() },
    'web',
    409,
  )
  await call(approve(p.ticket), 'web', 409)
  await call(approve(p.ticket), 'desktop', 409)
  await call({ type: 'inferenceTrial', ticket: p.ticket, choice }, 'web', 409)
  await api.send(api.command(await api.get(), { type: 'edit', edit: p.edit }, 'desktop'), 409)
  const failed = await trial(p.ticket, bad)
  assert.equal(failed.inferenceTrial.valid, false)
  assert.equal((await status()).inferenceTrial, undefined)
  assert.ok(!JSON.stringify((await status()).pending).includes('broken'))
  await trial(p.ticket, choice, 409)
  await call(approve(p.ticket, bad, true), 'desktop', 409)
  await call(approve(p.ticket, bad), 'desktop', 409)
  await call({ type: 'decide', ticket: p.ticket, accept: false }, 'desktop')
  assert.equal((await status()).data.account.available, initial)
  const { pending } = await draft()
  const tested = await trial(pending.ticket, choice)
  assert.ok(tested.inferenceTrial.valid)
  await call(approve(pending.ticket, bad), 'desktop', 409)
  await call(approve(pending.ticket, { ...choice, mode: 'public' }), 'desktop', 409)
  await call(approve(pending.ticket), 'desktop', 200, tested)
  await call(approve(pending.ticket), 'desktop', 409, tested)
  const confirmed = await status()
  assert.equal(confirmed.data.account.available, initial - 10_000_000)
  assert.equal(confirmed.data.inference.receipts[0].ticket, pending.ticket)
  assert.equal(confirmed.data.inference.orders.length, 1)
  assert.ok(!JSON.stringify(confirmed.data.inference).includes('encrypted'))
  await call({ type: 'revoke' }, 'desktop')
  assert.equal((await status()).data, undefined)
  assert.equal((await raw('desktop', { type: 'status' })).desktopInference.orders.length, 1)
})

const command = async (api, edit, role = 'simulator', http = 200) =>
  api.send(api.command(await api.get(), { type: 'edit', edit }, role), http)
const action = (epoch, kind, fields = {}) => ({
  type: 'inferenceTime',
  order: 1,
  epoch,
  event: { kind, ...fields },
})
const go = async (link, source = choice) => {
  const { pending } = await link.draft()
  const result = await link.trial(pending.ticket, source)
  assert.ok(result.inferenceTrial.valid)
  return link.call(approve(pending.ticket, source), 'desktop')
}

test('the panel rejects wallet overrides, forged prices, changed terms, and calls from a different browser', async (t) => {
  const api = await fixture(t)
  const { status, call, draft, raw } = await connect(api)
  const quote = await call({ type: 'inferenceQuote', terms: start })
  const intent = randomUUID()
  const propose = { type: 'inferencePropose', intent, quote }
  const initial = await status()
  for (const field of [
    'wallet',
    'walletId',
    'customer',
    'requestId',
    'nonce',
    'salt',
    'deadline',
    'limit',
    'revision',
    'price',
    'consent',
    'epoch',
  ]) {
    await call({ type: 'inferenceQuote', terms: { ...start, [field]: 23 } }, 'web', 422)
    await call({ ...propose, [field]: 23 }, 'web', 422)
  }
  await call({ ...propose, quote: { ...quote, amount: 1 } }, 'web', 409)
  await call({ ...propose, quote: { ...quote, price: { ...quote.price, check: 0 } } }, 'web', 409)
  await call({ ...propose, quote: { ...quote, terms: { ...start, model: 'orion' } } }, 'web', 409)
  await call({ ...propose, quote: { ...quote, epoch: 30 } }, 'web', 409)
  await call({ ...propose, quote: { ...quote, terms: { ...start, seed: 43 } } }, 'web', 409)
  await call({ ...propose, quote: { ...quote, terms: { ...start, salt: 1 } } }, 'web', 422)
  await call({ ...propose, intent: '-'.repeat(37) }, 'web', 409)
  for (const role of ['operator', 'simulator', 'desktop']) await call(propose, role, 409)
  assert.equal((await status()).serial, initial.serial)
  const { pending } = await draft()
  const t0 = await status()
  const foreign = (action) => api.post('panel', { role: 'web', client: 'other', action })
  const view = await foreign({ type: 'status' })
  for (const name of [
    'data',
    'code',
    'pending',
    'desktopInference',
    'ticketPrefix',
    'receipt',
    'site',
    'inferenceTrial',
  ]) {
    assert.ok(!(name in view), name)
  }
  await api.post(
    'panel',
    {
      role: 'web',
      client: 'other',
      action: {
        type: 'inferenceQuote',
        terms: start,
        run: t0.run,
        workspace: t0.workspace,
        serial: t0.serial,
      },
    },
    409,
  )
  const publicView = (await api.get()).inference
  assert.equal(publicView.receipts, undefined)
  await call(approve(pending.ticket, choice, true), 'desktop')
  const clean = (await api.get()).inference.orders[0]
  for (const name of ['units', 'passport', 'consent', 'ticket']) assert.ok(!(name in clean))
  await call(
    {
      ...propose,
      quote: await call({ type: 'inferenceQuote', terms: start }),
      intent: pending.ticket.split('-inference-')[1],
    },
    'web',
    409,
  )
  await raw('web', { type: 'pair', code: '000000' }, 409)
  assert.equal((await status()).data.inference.orders.length, 1)
})

test('an unaffordable order creates no pending approval and no journal edit', async (t) => {
  const api = await fixture(t)
  const source = (await api.get('catalog')).find((p) => p.scenario === 'normal')
  const plan = { ...source, orders: 1, frames: 1, limit: 1, funds: 9_999_999 }
  await api.send(api.command(await api.get(), { type: 'run', plan, play: false }))
  const { status, draft } = await connect(api)
  const path = join(api.dir, 'runs.json')
  const before = await readFile(path)
  const s = await status()
  assert.ok(s.data.account.available < 10_000_000)
  await draft(start, 409)
  const after = await status()
  assert.deepEqual(after.data, s.data)
  assert.equal(after.pending, null)
  assert.deepEqual(await readFile(path), before)
})

test('only Simulator changes faults or expires a dispute. A stale step cannot unlock a different attempt', async (t) => {
  const api = await fixture(t)
  const link = await connect(api)
  const { call, status, step, draft } = link
  await go(link)
  const detail = { type: 'inferenceDetail', order: 1, unit: 10, attempt: 1 }
  const choose = action(1, 'configure', { fault: 'smaller' })
  for (const role of ['desktop', 'web', 'operator']) await command(api, choose, role, 409)
  await call({ ...choose, type: 'inferenceStep' }, 'web', 409)
  const setup = api.command(await api.get(), { type: 'edit', edit: choose })
  const saved = await api.send(setup)
  assert.equal(saved.inference.orders[0].fault, 'smaller')
  assert.deepEqual((await api.send(setup)).inference, saved.inference)
  await call(detail, 'web', 409)
  await step('batch')
  const stale = await status()
  await step('submit')
  await step('verify', 409)
  await step('pay', 409)
  await step('publish')
  await step('verify')
  const evidence = await call(detail)
  assert.equal(evidence.comparison.first, 119)
  assert.equal(evidence.comparison.matched, 509)
  await call(detail, 'desktop', 409)
  await command(api, action(6, 'configure', { fault: 'clean' }), 'simulator', 409)
  await step('expire', 409)
  await step('pay', 409)
  await command(api, action(6, 'expire'))
  const after = (await status()).data.inference.orders[0]
  assert.equal(after.paid, 9)
  assert.equal(after.last.decision, 'timeout')
  assert.equal(after.last.costs.disputes, 0)
  assert.equal(after.last.costs.work, 0)
  await step('retry')
  const old = { type: 'inferenceStep', epoch: 3, order: 1, event: { kind: 'submit' } }
  await call(old, 'web', 409, stale)
  await call(old, 'web', 409)
  await call(
    { type: 'inferenceQuote', terms: { kind: 'collect', order: 1, unit: 10, attempt: 1 } },
    'web',
    409,
  )
  assert.equal((await status()).data.inference.orders[0].last.phase, 'leased')
  for (const k of ['submit', 'publish', 'verify']) await step(k)
  await step('pay', 409)
  const request = { kind: 'collect', order: 1, unit: 10, attempt: 2 }
  const { pending: p } = await draft(request)
  const read = { type: 'inferenceResult', order: 1, unit: 10 }
  await call(read, 'desktop', 409)
  await call({ type: 'decide', ticket: p.ticket, accept: true }, 'desktop')
  await call({ type: 'inferenceQuote', terms: request }, 'web', 409)
  await call(read, 'web', 409)
  const result = await call(read, 'desktop')
  assert.equal(result.attempt, 2)
  assert.deepEqual(result.tokens, evidence.reference)
  assert.deepEqual(await call(detail), evidence)
  await step('wait')
  await step('pay')
  await step('pay', 409)
  assert.equal((await status()).data.inference.orders[0].totals.returned, 810000)
  assert.deepEqual(await call(read, 'desktop'), result)
})

test('a public export replays the same economics without the paired session, input choice, or seed', async (t) => {
  const api = await fixture(t)
  const link = await connect(api)
  const pass = { ...start, seed: 473322 }
  const picked = { sample: 'report', mode: 'public' }
  const { pending } = await link.draft(pass)
  await link.trial(pending.ticket, picked)
  await link.call(approve(pending.ticket, picked), 'desktop')
  for (const kind of [
    'batch',
    'submit',
    'publish',
    'verify',
    'resolve',
    'retry',
    'submit',
    'publish',
    'verify',
    'wait',
    'pay',
  ])
    await link.step(kind)
  const state = await api.get()
  const report = await api.get('report/' + state.run)
  const serialized = JSON.stringify(report)
  assert.ok(!serialized.includes(pending.ticket))
  assert.ok(!serialized.includes('"sample":"report"'))
  assert.ok(!serialized.includes('"mode":"public"'))
  assert.ok(!serialized.includes('"seed":473322'))
  const exported = join(api.dir, 'export.json')
  await writeFile(exported, serialized)
  const replay = JSON.parse(execFileSync(exe, ['--replay', exported], { encoding: 'utf8' }))
  assert.deepEqual(replay.balance, state.summary.balance)
  const desktop = await link.raw('desktop', { type: 'status' })
  assert.deepEqual(desktop.data.inference.orders[0].consent.choice, picked)
  assert.equal(desktop.data.inference.orders[0].passport.seed, pass.seed)
})

const deploy = {
  kind: 'deploy',
  funding: 120000000,
  spec: {
    replicas: 3,
    image: 1,
    apiRate: 30000,
    cpu: 500,
    memory: 512,
    dbCpu: 1000,
    dbMemory: 2048,
    regions: ['north', 'west', 'east'],
    disk: 20,
    port: 3000,
    browser: true,
    check: true,
    startExtra: 0,
    cap: 120000000,
  },
}

async function addServices(link, format) {
  const { call } = link
  if (format === 6) {
    const brief = {
      title: 'Мост',
      scene: 'bridge',
      blender: '4.3',
      first: 1,
      count: 100,
      resolution: 1080,
      vram: 8,
      deadline: 3600,
      budget: 25000000,
      risk: 20000,
      outage: true,
    }
    const trial = []
    for (let i = 0; i < 2; i++) trial.push((await call({ type: 'trial', brief })).trial)
    const { offers } = await call({ type: 'estimate', brief })
    const { pending } = await call({ type: 'propose', intent: randomUUID(), offer: offers[1], trial })
    await call({ type: 'decide', ticket: pending.ticket, accept: true }, 'desktop')
  }
  if (format >= 7) {
    const { pending } = await call({ type: 'cloudPropose', change: deploy, epoch: 0 })
    await call({ type: 'decide', ticket: pending.ticket, accept: true }, 'desktop')
  }
  if (format === 8) {
    const { pending } = await call({
      type: 'storagePropose',
      terms: { kind: 'place', intervals: 2 },
      epoch: 0,
      intent: randomUUID(),
    })
    await call({ type: 'decide', ticket: pending.ticket, accept: true, file: 'atlas' }, 'desktop')
  }
}

for (const [format, binary] of [
  [6, process.env.WEB02_BINARY],
  [7, process.env.WEB03_BINARY],
  [8, process.env.WEB04_BINARY],
]) {
  test(
    'format ' + format + ' to 9 keeps the old bytes, handles a lost approval and restores only one reserve',
    async (t) => {
      t.diagnostic(
        binary
          ? 'Reader: Web 0.' + (format - 4) + ' binary'
          : 'Reader: current binary, compatibility with previous readers not checked',
      )
      const api = await fixture(t, binary)
      const old = await connect(api)
      await addServices(old, format)
      const before = (await old.status()).data
      await api.stop()
      const path = join(api.dir, 'runs.json')
      const source = await readFile(path, 'utf8')
      const backup = path + '.v' + format + '.bak'
      assert.equal(JSON.parse(source).format, format)
      await api.boot()
      const link = await connect(api)
      const { pending } = await link.draft()
      const tested = await link.trial(pending.ticket, choice)
      assert.equal(await readFile(path, 'utf8'), source)
      // Simulate a stop between the creation of the backup and the atomic journal rename.
      if (format === 8) await hardLink(path, backup)
      // Discard the success reply. The next process must recover it from disk.
      await link.call(approve(pending.ticket), 'desktop')
      await api.stop()
      assert.equal(await readFile(backup, 'utf8'), source)
      assert.equal(JSON.parse(await readFile(path)).format, 9)
      await api.boot()
      assert.equal((await link.status()).linked, false)
      const next = await connect(api)
      await next.call(approve(pending.ticket), 'desktop', 409, tested)
      const restored = await next.status()
      assert.equal(restored.pending, null)
      assert.equal(restored.data.inference.receipts[0].ticket, pending.ticket)
      assert.equal(restored.data.inference.orders.length, 1)
      assert.equal(restored.data.account.available, before.account.available - 10000000)
      for (const key of ['orders', 'storage', 'cloud'])
        if (before[key]) assert.deepEqual(restored.data[key], before[key])
      const quote = await next.call({ type: 'inferenceQuote', terms: start })
      await next.call(
        { type: 'inferencePropose', quote, intent: pending.ticket.split('-inference-')[1] },
        'web',
        409,
      )
      await api.stop()
      await copyFile(backup, path)
      await api.boot(binary)
      const rollback = await connect(api)
      assert.deepEqual((await rollback.status()).data, before)
      await api.stop()
      if (format === 8) {
        await writeFile(backup, 'unrelated')
        await api.boot()
        const conflict = await connect(api)
        const { pending: p } = await conflict.draft()
        await conflict.call(approve(p.ticket, choice, true), 'desktop', 409)
        assert.equal((await conflict.status()).data.account.available, before.account.available)
        assert.equal((await conflict.status()).data.inference.orders.length, 0)
        assert.equal(await readFile(backup, 'utf8'), 'unrelated')
        assert.equal(await readFile(path, 'utf8'), source)
      }
    },
  )
}

test('four services share one Studio 01 balance at each revision, and preserve the other wallets', async (t) => {
  const api = await fixture(t)
  const link = await connect(api)
  const before = await api.get()
  const initial = await link.status()
  const sum = (rows, key) => rows.reduce((acc, o) => acc + o[key], 0)
  const own = sum(initial.data.orders, 'reserved')
  const all = sum(before.net.orders, 'reserved')
  assert.ok(all > own && own > 0)
  await addServices(link, 8)
  await go(link)
  const reconcile = async () => {
    const web = await link.status()
    const desktop = await link.raw('desktop', { type: 'status' })
    const snapshot = await api.get()
    const b = snapshot.summary.balance
    const data = web.data
    const ai = data.inference.totals
    const holds = own + data.cloud.held + data.storage.totals.held + ai.held
    assert.equal(snapshot.revision, web.revision)
    assert.equal(web.revision, desktop.revision)
    assert.deepEqual(desktop.data.account, data.account)
    assert.deepEqual(desktop.data.inference.totals, ai)
    assert.deepEqual(snapshot.inference.totals, ai)
    assert.equal(b.reserved, all - own + holds)
    assert.equal(data.account.available, initial.data.account.available - 120480000 - ai.funded + ai.returned)
    assert.deepEqual(snapshot.net.customers.slice(1), before.net.customers.slice(1))
    assert.equal(b.initial, b.available + b.reserved + b.paid + b.charges)
    assert.equal(b.paid - before.summary.balance.paid, ai.work)
    assert.equal(b.charges - before.summary.balance.charges, ai.fees + ai.disputes + ai.checks)
    assert.equal(b.returned - before.summary.balance.returned, ai.returned)
  }
  await reconcile()
  for (const k of [
    'batch',
    'submit',
    'publish',
    'verify',
    'resolve',
    'retry',
    'submit',
    'publish',
    'verify',
    'wait',
    'pay',
  ]) {
    await link.step(k)
    await reconcile()
  }
})

test('a fresh draft expires on a Simulator change. A new run removes the private order and trial', async (t) => {
  const api = await fixture(t)
  const link = await connect(api)
  const before = await link.status()
  const { pending } = await link.draft()
  await link.trial(pending.ticket, choice)
  await command(api, { type: 'inferenceSeries', epoch: 0, drift: false })
  const expired = await link.status()
  assert.equal(expired.receipt.status, 'expired')
  assert.equal(expired.pending, null)
  assert.equal(expired.data.account.available, before.data.account.available)
  await link.call(approve(pending.ticket), 'desktop', 409)
  await command(api, { type: 'inferenceSeries', epoch: 1, drift: false }, 'simulator', 409)
  await go(link)
  const plan = (await api.get('catalog')).find((row) => row.scenario === 'normal')
  await api.send(api.command(await api.get(), { type: 'run', plan, play: false }))
  const reset = await link.status()
  assert.notEqual(reset.run, expired.run)
  assert.equal(reset.data.inference.orders.length, 0)
  assert.equal(reset.data.inference.receipts.length, 0)
  assert.equal(reset.data.inference.series, null)
  assert.equal(reset.pending, null)
  assert.equal(reset.receipt, null)
})

test('with render settled and no Cloud or storage the entire reserve belongs to inference', async (t) => {
  const api = await fixture(t)
  const plan = (await api.get('catalog')).find((row) => row.scenario === 'normal')
  let state = await api.send(
    api.command(await api.get(), { type: 'run', plan: { ...plan, orders: 1, frames: 1 }, play: false }),
  )
  for (let i = 0; state.summary.balance.reserved && i < 200; i++)
    state = await api.send(api.command(state, { type: 'step' }))
  assert.equal(state.summary.balance.reserved, 0)
  const link = await connect(api)
  const web = await go(link)
  const desktop = await link.raw('desktop', { type: 'status' })
  const holds = (await api.get()).summary.balance.reserved
  assert.equal(holds, 10000000)
  assert.equal(web.data.inference.totals.held, holds)
  assert.equal(desktop.data.inference.totals.held, holds)
  const { pending } = await link.draft({ kind: 'close', order: 1 })
  await link.step('batch', 409)
  await link.call({ type: 'decide', ticket: pending.ticket, accept: true }, 'desktop')
  const result = await api.get()
  assert.equal(result.summary.balance.reserved, 0)
  assert.equal(result.inference.totals.returned, holds)
  assert.deepEqual(result.net.customers, state.net.customers)
})
test('inference steps reject nested wallet data or stale attempts before changing the ledger', async (t) => {
  const api = await fixture(t)
  const link = await connect(api)
  await go(link)
  const before = await link.status()
  const epoch = before.data.inference.epoch
  for (const key of [
    'walletId',
    'customer',
    'requestId',
    'deadline',
    'limit',
    'revision',
    'salt',
    'attempt',
  ]) {
    await link.call(
      { type: 'inferenceStep', order: 1, epoch, event: { kind: 'batch', [key]: 99 } },
      'web',
      422,
    )
  }
  await api.post(
    'commands',
    api.command(await api.get(), { type: 'edit', edit: action(epoch, 'batch', { attempt: 1 }) }, 'simulator'),
    422,
  )
  assert.deepEqual((await link.status()).data, before.data)
  for (const kind of ['batch', 'submit', 'publish', 'verify', 'resolve', 'retry']) await link.step(kind)
  const retried = await link.status()
  await link.call(
    {
      type: 'inferenceStep',
      order: 1,
      epoch: retried.data.inference.epoch,
      event: { kind: 'submit', attempt: 1 },
    },
    'web',
    422,
  )
  assert.deepEqual((await link.status()).data, retried.data)
})
