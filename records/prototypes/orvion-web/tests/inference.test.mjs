import { test } from 'node:test'
import assert from 'node:assert/strict'
import {
  costRows,
  durations,
  labLink,
  models,
  nextStep,
  passRows,
  pointer,
  rateRows,
  runById,
  serviceReserves,
  spent,
  stage,
} from '../../orvion-simulator/ui/network/inference.js'
import { readRoute, requestRoute, route } from '../src/render/domain.js'

test('inference URLs preserve run, unit and attempt without opening another service', () => {
  for (const [screen, slug] of Object.entries({
    inference: '',
    inferenceNew: '/new',
    progress: '/progress/5',
    compare: '/compare/5',
    settlement: '/billing/5',
  })) {
    assert.equal(route(screen, 5), '#/inference' + slug)
    assert.equal(readRoute('#/inference' + slug).page, screen)
    assert.equal(readRoute('#/inference' + slug).job, 0)
  }
  const r = readRoute(route('compare', 5, { unit: 10, attempt: 1 }))
  assert.deepEqual([r.inference, r.launch, r.unit, r.attempt], [true, 5, 10, 1])
  assert.equal(readRoute('#/inference/progress/0').launch, -1)
  assert.equal(readRoute('#/inference/billing/17/extra').launch, -1)
  assert.equal(readRoute('#/workspace/settlement').page, 'overview')
  assert.equal(readRoute('#/storage/billing/6').file, 6)
  assert.equal(readRoute('#/workspace/billing/7').job, 7)
})

test('only an explicit follow opens an inference ticket and retains the relevant order and attempt', () => {
  const target = (kind) =>
    requestRoute({
      ticket: 'W1-2-inference-test',
      edit: { run: { order: 3, terms: { kind, unit: 10, attempt: 2 } } },
    })
  assert.equal(readRoute(target('launch')).ticket, 'W1-2-inference-test')
  assert.equal(target('collect'), '#/inference/compare/3?unit=10&attempt=2')
  assert.equal(target('close'), '#/inference/billing/3')
  assert.equal(requestRoute(null), '#/workspace/new')
})

test('a pending Cloud or Storage request opens its own workspace without a Render ticket', () => {
  for (const [kind, page] of Object.entries({
    deploy: 'plan',
    topUp: 'plan',
    refund: 'plan',
    restore: 'data',
    stop: 'services',
  })) {
    const approval = { change: { kind } }
    assert.equal(requestRoute({ edit: { approval } }), '#/cloud/' + page)
  }
  for (const [kind, suffix] of Object.entries({ place: '', recover: '/recovery/4', cancel: '/billing/4' })) {
    const quote = { order: 4, terms: { kind } }
    assert.equal(requestRoute({ edit: { quote } }), '#/storage' + suffix)
  }
  assert.equal(requestRoute({ edit: { offer: {} } }), '#/workspace/new')
})

test('one studio reserve includes the four ledgers and can be inference only', () => {
  const data = { orders: [], inference: { totals: { held: 1_720_000 } } }
  assert.equal(serviceReserves(data).total, 1_720_000)
  assert.equal(serviceReserves({ orders: [] }).total, 0)
  const res = serviceReserves({
    ...data,
    orders: [{ reserved: 202 }, { reserved: 104 }],
    cloud: { held: 1000 },
    storage: { totals: { held: 786 } },
  })
  assert.equal(res.total, 1_722_092)
  assert.deepEqual(
    res.rows.map((row) => row[2]),
    ['orders', 'cloud', 'storage', 'inference'],
  )
})

test('the ten-request fixture never charges the returned reserve as an expense', () => {
  const t = {
    work: 8_000_000,
    checks: 990_000,
    disputes: 90_000,
    fees: 200_000,
    held: 0,
    returned: 720_000,
    funded: 10_000_000,
  }
  assert.equal(spent(t), 9_280_000)
  assert.equal(spent(t) + t.returned + t.held, t.funded)
  const costs = Object.fromEntries(costRows(t))
  assert.equal(costs['Расходы'], '9,28 ORV')
  assert.equal(costs['Возврат'], '0,72 ORV')
  const price = { work: 800000, check: 90000, dispute: 90000, fee: 20000 }
  assert.equal(rateRows({ price, amount: t.funded }, 10).at(-1)[1], '10,00 ORV')
  assert.equal(durations({ lease: 8, review: 4, objection: 6, dispute: 12, assign: 96 }).length, 5)
  for (const model of Object.keys(models))
    assert.ok(passRows({ model, seed: 347 }).some(([, n]) => String(n).includes('347')))
})

test('every order phase has a label and at most one legal next event', () => {
  const steps = {
    funded: 'batch',
    leased: 'submit',
    delivered: 'publish',
    submitted: 'verify',
    incompatible: 'verify',
    accepted: 'wait',
    payable: 'pay',
    disputed: 'resolve',
    retry: 'retry',
    paid: null,
    refunded: null,
  }
  for (const [phase, next] of Object.entries(steps)) {
    const o = { id: 4, phase, canRetry: true }
    assert.ok(stage(o)[0])
    assert.equal(nextStep(o)?.[0] ?? null, next)
    assert.equal(labLink(o), 'inference/4')
  }
  assert.ok(!nextStep({ phase: 'retry', canRetry: false }))
  assert.equal(pointer({ phase: 'disputed' }), 'compare')
  assert.equal(pointer({ phase: 'paid' }), 'settlement')
  const orders = [{ id: 1 }, { id: 2 }]
  assert.equal(runById(orders, 0).id, 2)
  assert.equal(runById(orders, 1).id, 1)
  assert.equal(runById(orders, -1), undefined)
})
