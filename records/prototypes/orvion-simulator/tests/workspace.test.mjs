import { test } from 'node:test'
import { randomUUID } from 'node:crypto'
import assert from 'node:assert/strict'
import { readFile, writeFile, copyFile } from 'node:fs/promises'
import { join } from 'node:path'
import { execFileSync } from 'node:child_process'
import { fixture, exe } from './network-fixture.mjs'

const brief = {
  title: 'Лунный мост',
  scene: 'bridge',
  first: 1,
  count: 100,
  blender: '4.3',
  resolution: 1080,
  vram: 8,
  budget: 25_000_000,
  risk: 20_000,
  deadline: 3600,
  outage: true,
}

async function pair(api) {
  const { post } = api
  const web = async (action, code = 200) => post('panel', { role: 'web', client: 'web-1', action }, code)
  const desktop = async (action, code = 200) => post('panel', { role: 'desktop', action }, code)
  const publicState = await web({ type: 'status' })
  assert.equal(publicState.linked, false)
  assert.ok(!publicState.data && !publicState.code)
  const { code } = await desktop({ type: 'issue' })
  assert.match(code, /^\d{6}$/)
  const paired = await web({ type: 'pair', code })
  assert.ok(paired.linked && paired.data.account)
  await web({ type: 'pair', code }, 409)
  const stamp = ({ workspace, run, serial }) => ({ workspace, run, serial })
  const view = (focus = {}) => web({ type: 'status', ...focus })
  const call = async (action, who = web, status = 200, s = null) =>
    who({ ...stamp(s || (await view())), ...action }, status)
  return { call, view, web, desktop }
}

async function tested(call, scene = brief) {
  const a = await call({ type: 'trial', brief: scene, altered: false })
  const b = await call({ type: 'trial', brief: scene, altered: false })
  assert.equal(a.trial, b.trial)
  assert.ok(a.preview.includes('ПРОБА'))
  assert.equal(a.preview, b.preview)
  return call({ type: 'estimate', brief: scene })
}

test('each link needs both current trial results even when a browser submits the expected value', async (t) => {
  const api = await fixture(t)
  const { call, web, view, desktop } = await pair(api)
  const { offers, trial } = await call({ type: 'estimate', brief })
  const submit = { type: 'propose', intent: randomUUID(), offer: offers[1], trial: [trial, trial] }
  await call(submit, web, 409)
  const first = await call({ type: 'trial', brief, altered: false })
  await call(submit, web, 409)
  const other = await call({ type: 'trial', brief, altered: true })
  assert.notEqual(other.trial, trial)
  assert.notEqual(first.preview, other.preview)
  await call(submit, web, 409)
  await tested(call, { ...brief, scene: 'dunes' })
  await call(submit, web, 409)
  await tested(call)
  await call({ type: 'revoke' }, desktop)
  const link = await pair(api)
  await link.call(submit, link.web, 409)
  assert.equal((await view()).pending, null)
})

test('a single desktop draft can be dismissed, revoked and safely retried', async (t) => {
  const api = await fixture(t)
  const { call, web, view, desktop } = await pair(api)
  const s = await view()
  const { offers, trial } = await tested(call)
  const draft = { type: 'propose', intent: randomUUID(), offer: offers[1], trial: [trial, trial] }
  await call({ ...draft, intent: '' }, web, 409)
  await call({ ...draft, intent: 'invalid/number' }, web, 409)
  await call({ ...draft, trial: [trial, 'different'] }, web, 409)
  await call({ ...draft, offer: { ...draft.offer, estimate: 1 } }, web, 409)
  await call({ type: 'propose', ...draft }, desktop, 409)
  const staged = await call(draft)
  const stranger = await api.post('panel', {
    role: 'web',
    client: 'web-2',
    action: { type: 'status', job: 1 },
  })
  assert.equal(stranger.linked, false)
  assert.ok(!stranger.data && !stranger.pending && !stranger.receipt)
  const direct = api.command(await api.get(), { type: 'edit', edit: staged.pending.edit }, 'desktop')
  await api.send(direct, 409)
  await call(draft, web, 409)
  const decide = { type: 'decide', ticket: staged.pending.ticket, accept: true }
  await call(decide, web, 409)
  assert.deepEqual((await view()).data.account, s.data.account)
  await call({ ...decide, accept: false }, desktop)
  await call(decide, desktop, 409, staged)
  await call(draft, web, 409, s)
  assert.equal((await view()).receipt.status, 'declined')
  const next = await call(draft)
  await call({ type: 'revoke' }, desktop)
  const now = await view()
  assert.ok(!now.linked && !now.data && !now.pending && !now.receipt)
  await call({ ...decide, ticket: next.pending.ticket }, desktop, 409, next)
  assert.equal((await api.get()).net.customers[0].available, s.data.account.available)
})

test('the only frame 37 must stop before payment for review, even without an outage', async (t) => {
  const api = await fixture(t)
  const { call, view, desktop } = await pair(api)
  const { offers, trial } = await tested(call, { ...brief, first: 37, count: 1, outage: false })
  const { pending } = await call({
    type: 'propose',
    intent: randomUUID(),
    offer: offers[1],
    trial: [trial, trial],
  })
  const { receipt } = await call({ type: 'decide', ticket: pending.ticket, accept: true }, desktop)
  const job = receipt.job
  await call({ type: 'advance', job, stop: 'review' })
  const { data } = await view({ job })
  assert.equal(data.orders.find((o) => o.id === job).paid, 0)
  assert.equal(data.detail.review?.frame, 1)
  assert.equal(data.detail.frames[0].state, 'checking')
})

test('confirmed order, disputed frame, restart and ZIP source use one journal', async (t) => {
  const api = await fixture(t)
  const { call, view, web, desktop } = await pair(api)
  const path = join(api.dir, 'runs.json')
  const old = await readFile(path)
  const { offers, trial } = await tested(call)
  const { ticketPrefix } = await view()
  const intent = randomUUID()
  const nextTicket = ticketPrefix + '-' + intent
  const d = await call({ type: 'propose', intent, offer: offers[1], trial: [trial, trial] })
  assert.equal(d.pending.ticket, nextTicket)
  assert.equal(d.ticketPrefix, undefined)
  const approve = { type: 'decide', ticket: d.pending.ticket, accept: true }
  await call(approve, desktop)
  await call(approve, desktop, 409, d)
  const result = await view()
  const { job } = result.receipt
  const scope = { job, frame: 37 }
  const o = result.data.orders.find((o) => o.id === job)
  assert.equal(o.reserved, offers[1].draft.budget)
  assert.equal(o.render.ticket, nextTicket)
  assert.notEqual(result.ticketPrefix, ticketPrefix)
  assert.deepEqual(await readFile(path + '.v5.bak'), old)
  await call({ type: 'advance', job, stop: 'review' })
  const review = (await view(scope)).data.detail.review
  assert.ok(review.frame !== 37)
  await api.send(
    api.command(await api.get(), { type: 'edit', edit: { type: 'challenge', id: review.id } }, 'web'),
    409,
  )
  const objection = await call({ type: 'object', id: review.id, reason: 'difference' })
  assert.equal((await view(scope)).data.detail.review.disputed, false)
  await call({ type: 'decide', ticket: objection.pending.ticket, accept: true }, desktop)
  await call({ type: 'advance', job, stop: 'recovery' })
  await call({ type: 'advance', job, stop: 'finish' })
  const final = await view(scope)
  assert.ok(final.data.detail.preview.includes('0037'))
  const own = final.data.orders
  const wallet = own.reduce(
    (sum, o) => sum + o.reserved + o.spent + Object.values(o.costs).reduce((a, b) => a + b, 0),
    0,
  )
  assert.equal(final.data.initial, final.data.account.available + wallet)
  const paidForJob = final.data.orders.find((o) => o.id === job)
  assert.equal(
    final.data.selectedSpend.reduce((a, b) => a + b, 0),
    paidForJob.budget - paidForJob.returned,
  )
  assert.equal(final.data.detail.frames.filter((f) => f.state === 'paid').length, 100)
  const events = final.data.detail.events.filter((e) => e.frame === 37)
  assert.equal(events.filter((e) => e.kind === 'payment').length, 1)
  for (const kind of ['late', 'expired']) assert.ok(events.some((e) => e.kind === kind))
  assert.equal(final.data.disputes.find((c) => c.id === review.id).ruling, 'accept')
  const batch = await call({ type: 'files', job, numbers: [1, 37, 100] })
  assert.equal(new Set(batch.files.map((f) => f.checksum)).size, 3)
  await call({ type: 'files', job, numbers: [101] }, web, 409)
  const state = await api.get()
  await api.stop()
  await api.boot()
  assert.deepEqual((await api.get()).net, state.net)
  assert.ok(!(await view()).linked)
  assert.equal(JSON.parse(await readFile(path)).format, 6)
  const reportFile = join(api.dir, 'report.json')
  await writeFile(reportFile, JSON.stringify(await api.get('report/' + final.run)))
  const replay = JSON.parse(execFileSync(exe, ['--replay', reportFile], { encoding: 'utf-8' }))
  assert.deepEqual(replay.stats, state.net.stats)
  assert.equal(replay.time, state.net.time)
  const reconnected = await pair(api)
  const restored = await reconnected.view(scope)
  assert.deepEqual(restored.data.detail, final.data.detail)
  assert.deepEqual(restored.data.account, final.data.account)
  await api.stop()
  await copyFile(path + '.v5.bak', path)
  await api.boot()
  assert.equal((await api.get()).net.orders.length, JSON.parse(old).record.plan.orders)
  await api.stop()
  await writeFile(path + '.v5.bak', 'unrelated')
  await api.boot()
  const a = await pair(api)
  await tested(a.call)
  const pending = await a.call({
    type: 'propose',
    intent: randomUUID(),
    offer: offers[1],
    trial: [trial, trial],
  })
  await a.call({ type: 'decide', ticket: pending.pending.ticket, accept: true }, a.desktop, 409)
  assert.deepEqual(await readFile(path), old)
  assert.equal((await api.get()).net.orders.length, JSON.parse(old).record.plan.orders)
})

const shop = {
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
}
const deploy = { kind: 'deploy', spec: shop, funding: 120000000 }
const requestCloud = (epoch = 0, change = deploy) => ({ type: 'cloudPropose', change, epoch })
const decision = (p, accept = true) => ({ type: 'decide', ticket: p.ticket, accept })

test('Cloud and Render share exactly one wallet prompt and unpairing withdraws both', async (t) => {
  const api = await fixture(t)
  const { web, view, call, desktop } = await pair(api)
  const initial = (await view()).data.account.available
  const { offers, trial } = await tested(call)
  const render = { type: 'propose', intent: randomUUID(), offer: offers[1], trial: [trial, trial] }
  const a = await call(render)
  await call(requestCloud(), web, 409)
  await call(decision(a.pending, false), desktop)
  const quote = await call({ type: 'cloudQuote', change: deploy })
  assert.equal(quote.price.forecast, 115488000)
  await call(requestCloud(), desktop, 409)
  const b = await call(requestCloud())
  assert.deepEqual(b.pending.edit.approval, quote)
  assert.equal(b.data.account.available, initial)
  await call(render, web, 409)
  await call(decision(b.pending), web, 409)
  await api.send(api.command(await api.get(), { type: 'edit', edit: b.pending.edit }, 'desktop'), 409)
  await call({ type: 'revoke' }, desktop)
  const publicView = await view()
  assert.ok(!publicView.data && !publicView.pending && !publicView.receipt)
  await call(decision(b.pending), desktop, 409, b)
  await call(requestCloud(), web, 409)
  assert.equal((await api.get()).net.customers[0].available, initial)
})

test('Cloud persists across an ambiguous reply and a format 6 restart with one reserve', async (t) => {
  const api = await fixture(t, process.env.WEB02_BINARY)
  const previousClient = await pair(api)
  const { call: renderCall, desktop: renderDesktop } = previousClient
  const { offers, trial } = await tested(renderCall)
  const { pending: render } = await renderCall({
    type: 'propose',
    trial: [trial, trial],
    offer: offers[1],
    intent: randomUUID(),
  })
  await renderCall(decision(render), renderDesktop)
  const path = join(api.dir, 'runs.json')
  const previous = await readFile(path, 'utf8')
  assert.equal(JSON.parse(previous).format, 6)
  const renderData = (await previousClient.view()).data
  await api.stop()
  await api.boot()
  const { web, call, desktop, view } = await pair(api)
  assert.deepEqual((await view()).data.orders, renderData.orders)
  const funds = renderData.account.available
  const oldState = await api.get()
  const turnOff = api.command(oldState, {
    type: 'edit',
    edit: { type: 'cloudTime', event: { kind: 'gateway', gateway: 0, online: false } },
  })
  const draft = await call(requestCloud())
  await call(decision(draft.pending), desktop)
  await call(decision(draft.pending), desktop, 409, draft)
  const applied = await view()
  assert.equal(applied.data.cloud.ticket, draft.pending.ticket)
  assert.equal(applied.data.account.available, funds - deploy.funding)
  assert.equal(applied.data.cloud.ready, 0)
  await api.send(turnOff, 409)
  assert.deepEqual((await api.get()).cloud.failed, [false, false])
  assert.equal(await readFile(path + '.v6.bak', 'utf8'), previous)
  assert.equal(JSON.parse(await readFile(path)).format, 7)
  for (const hours of [0, 0, 1])
    await call({ type: 'cloudAdvance', hours, epoch: (await view()).data.cloud.epoch })
  const c = (await view()).data.cloud
  assert.equal(c.ready, 4)
  assert.equal(c.spent, 154000)
  const stranger = await api.post('panel', { role: 'web', client: 'other', action: { type: 'status' } })
  assert.ok(!stranger.data && !stranger.pending && !stranger.receipt)
  assert.ok(!(await api.get()).cloud.spec)
  const revision2 = { ...deploy, funding: 0, spec: { ...shop, startExtra: 10 } }
  const pending = (await call(requestCloud(c.epoch, revision2))).pending
  const state = await api.get()
  const pulse = { type: 'edit', edit: { type: 'cloudTime', event: { kind: 'tick', hours: 1 } } }
  await api.send(api.command(state, pulse, 'web'), 409)
  await api.send(api.command(state, pulse))
  await call(decision(pending), desktop, 409)
  await call(requestCloud(c.epoch, revision2), web, 409)
  const finalDraft = await call(requestCloud((await view()).data.cloud.epoch, revision2))
  await call(decision(finalDraft.pending), desktop)
  assert.deepEqual(await call({ type: 'cloudReplay', number: 1 }), {
    original: 1,
    current: 2,
    ticket: draft.pending.ticket,
  })
  const expected = (await view()).data
  assert.deepEqual(expected.cloud.slots, c.slots)
  assert.equal(expected.account.available, applied.data.account.available)
  await api.stop()
  await api.boot()
  assert.ok(!(await view()).linked)
  const again = await pair(api)
  const restored = (await again.view()).data
  assert.deepEqual(restored, expected)
  assert.equal(JSON.parse((await again.call({ type: 'cloudExport' })).payload).checkpoint, c.writes + 3600)
  await api.stop()
  await copyFile(path + '.v6.bak', path)
  await api.boot(process.env.WEB02_BINARY)
  const restoredRender = await pair(api)
  assert.deepEqual((await restoredRender.view()).data.orders, renderData.orders)
  assert.equal((await restoredRender.view()).data.account.available, funds)
  await api.stop()
  // A collision at the backup path must not consume any funds.
  await writeFile(path + '.v6.bak', 'unrelated')
  await api.boot()
  const conflict = await pair(api)
  const request = await conflict.call(requestCloud())
  await conflict.call(decision(request.pending), conflict.desktop, 409)
  const after = (await conflict.view()).data
  assert.equal(after.cloud, null)
  assert.equal(after.account.available, funds)
  assert.equal(await readFile(path, 'utf8'), previous)
  assert.equal(await readFile(path + '.v6.bak', 'utf8'), 'unrelated')
})
