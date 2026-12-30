import assert from 'node:assert/strict'
import test from 'node:test'
import {
  UNIT,
  initialDraft,
  estimate,
  initialOrders,
  placeOrder,
  advanceOrder,
  stats,
  summary,
  canDispute,
  matchesFrame,
  frameState,
  parseMoney,
  initialCloud,
  pricing,
  horizon,
  intervals,
  cloudState,
  frameCount,
  durationText,
} from '../src/model.js'

const byId = (id) => initialOrders().find((o) => o.id === id)
const counters = (o) => stats.map(([key]) => summary(o)[key])

test('A17.1 · пять независимых показателей и две попытки кадра 37', () => {
  const o = byId('B100')
  assert.deepEqual(counters(o), [62, 62, 60, 55, 48])
  assert.equal(summary(o).missing, 7)
  assert.equal(summary(o).ready, 12)
  assert.equal(summary(o).eligible, 5)
  assert.equal(summary(o).working, 8)
  assert.equal(o.frames[36].retry, true)
  assert.equal(o.frames[36].paid, true)
  assert.equal(canDispute(o.frames[36]), false)
  assert.equal(canDispute(o.frames[55]), true)
  assert.equal(summary(o).spent, 55 * o.rate)
})

test('B094 · получение файла 37 не меняет оплату', () => {
  const o = byId('B094')
  assert.deepEqual(counters(o), [100, 100, 100, 100, 99])
  assert.deepEqual(
    o.frames.filter((f) => matchesFrame(f, 'missing')).map((f) => f.n),
    [37],
  )
  const before = summary(o)
  o.frames[36].downloaded = true
  const after = summary(o)
  assert.equal(after.missing, 0)
  assert.equal(after.spent, before.spent)
  assert.equal(after.returned, before.returned)
})

test('B099 · спор удерживает только один кадр', () => {
  let o = byId('B099')
  const f = o.frames[179]
  for (let i = 0; i < 4; i++) o = advanceOrder(o)
  assert.equal(f.disputed, true)
  assert.equal(o.frames[179], f)
  assert.equal(summary(o).paid, 239)
  assert.equal(summary(o).locked, o.rate)
  assert.equal(summary(o).returned, 0)
  assert.equal(summary(o).done, false)
})

test('Досрочное закрытие · расчёт включает только выданные задания', () => {
  let o = { ...byId('B100'), closed: true }
  assert.equal(summary(o).locked, 15 * o.rate)
  for (let i = 0; i < 4; i++) o = advanceOrder(o)
  const s = summary(o)
  assert.equal(s.paid, 70)
  assert.equal(s.status, 'closed')
  assert.equal(frameState(o.frames[70], true)[0], 'Отменён')
  assert.equal(s.returned, 9500000)
  assert.equal(summary({ ...byId('B097'), closed: true }).returned, 6000000)
})

test('Форма · дробная цена и границы числа кадров', () => {
  assert.equal(parseMoney('0,125'), 125000)
  assert.equal(parseMoney('2.000001'), 2000001)
  for (const text of ['-1', '+2', '1.0000001', '1e3', 'a', '1,', '']) assert.equal(parseMoney(text), null)
  for (const value of ['', '0', '-1', '1e3', '3.6', '1001', '1.0'])
    assert.equal(estimate({ ...initialDraft(), count: value }).countValid, false)
  for (const value of ['0', '0,009999', '10.000001', 'abc'])
    assert.equal(estimate({ ...initialDraft(), rate: value }).rateValid, false)
  const draft = initialDraft()
  const o = placeOrder(draft, 'B101')
  assert.equal(o.limit, 21 * UNIT)
  assert.equal(o.rate, 150000)
  assert.equal(estimate({ ...draft, count: '1000', rate: '10' }).total > 248800000, true)
})

test('Cloud · резерв и лимит ограничивают срок независимо', () => {
  const c = initialCloud()
  const p = pricing(c)
  assert.equal(p.rate, 154000)
  assert.equal(p.period, 110880000)
  assert.equal(p.forecast, 115488000)
  assert.equal(p.minimum, 4762000)
  assert.equal(c.balance - p.hold, 11200000)
  assert.equal(intervals(c), 72)
  assert.equal(intervals({ ...c, balance: 1000 * UNIT }), Math.floor((c.budget - c.used) / p.rate))
  assert.equal(intervals({ ...c, balance: p.hold - 1 }), 0)
  assert.equal(intervals({ ...c, budget: c.used + 1 }), 0)
  assert.equal(horizon({ ...c, replicas: 4 }).byReserve, 60)
  assert.equal(pricing({ ...c, volume: 40 }).copies, 2 * p.copies)
  assert.equal(cloudState(c)[0], 'Частично доступно')
  assert.equal(cloudState({ ...c, ready: 3, db: false })[0], 'База недоступна')
  assert.equal(cloudState({ ...c, stopped: true })[0], 'Остановлено')
})

test('Русские подписи для чисел', () => {
  assert.equal(durationText(72), '72 интервала')
  assert.equal(durationText(21), '21 интервал')
  assert.equal(frameCount(11), '11 кадров')
  assert.equal(frameCount(23), '23 кадра')
})

test('Нагрузка на модель · все 1 000 размеров заказов и 500 500 кадров', () => {
  let total = 0
  for (let n = 1; n <= 1000; n++) {
    const draft = {
      ...initialDraft(),
      count: String(n),
      rate: ['0,01', '0,123457', '0.2', '0,98765', '10'][n % 5],
    }
    let o = placeOrder(draft, 'load-' + n)
    total += n
    let prev = summary(o)
    for (let i = 0; i < 3; i++) {
      o = advanceOrder(o)
      const current = summary(o)
      assert.equal(current.count, n)
      assert.ok(Number.isSafeInteger(current.spent))
      assert.ok(current.reserve >= current.locked && current.locked >= 0)
      assert.ok(current.submitted >= current.accepted && current.accepted >= current.paid)
      assert.equal(current.spent + current.reserve + current.returned, o.limit)
      for (const [key] of stats) assert.ok(current[key] >= prev[key])
      prev = current
    }
    assert.equal(prev.paid, n)
    assert.equal(prev.done, true)
    assert.equal(prev.reserve, 0)
    assert.equal(prev.downloaded, 0)
    assert.equal(prev.missing, n)
    assert.deepEqual(summary(advanceOrder(o)), prev)
  }
  assert.equal(total, 500500)
})
