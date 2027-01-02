import test from 'node:test'
import { displayFrame, frameNumber } from '../../orvion-simulator/ui/network/render/terms.js'
import assert from 'node:assert/strict'
import {
  readRoute,
  route,
  cleanBrief,
  demo,
  totals,
  rowsCSV,
  combine,
  mark,
  sequence,
  plan,
  toMicros,
} from '../src/render/domain.js'
import { checked, crc32, zip } from '../src/render/archive.js'

test('scene numbers preserve positions for other jobs and use the range for Web renders', () => {
  const net = { orders: [{}, { render: { offer: { brief: { first: 30 } } } }] }
  assert.equal(displayFrame(net, { job: 1, frame: 8 }), 8)
  assert.equal(displayFrame(net, { job: 2, frame: 8 }), 37)
  assert.equal(frameNumber(net.orders[1], 21), 50)
})

test('Web routes preserve a specific job, tab and frame', () => {
  const r = readRoute(route('job', 52, { frame: 37, tab: 'checks' }))
  assert.deepEqual([r.page, r.job, r.frame, r.tab], ['job', 52, 37, 'checks'])
  assert.equal(readRoute('#/workspace/job/-1?frame=NaN').job, 0)
  assert.equal(readRoute('#/workspace/job/1?frame=1000000').frame, 0)
  assert.equal(readRoute(route('billing', 5, { tab: 'disputes', dispute: 27 })).dispute, 27)
  assert.equal(readRoute('#/workspace/billing/5?dispute=-1').dispute, 0)
  assert.equal(readRoute('').page, 'overview')
})

test('Studio requires valid frame bounds, budget and exact decimal amounts', () => {
  assert.equal(toMicros('0,002001'), 2001)
  for (const invalid of ['', '-1', '0.0000001', '0.1e1', '33-', '1.002.3', 'В'])
    assert.ok(Number.isNaN(toMicros(invalid)))
  const b = cleanBrief(demo)
  assert.equal(b.title, 'Лунный мост')
  assert.equal(b.count, 100)
  assert.equal(b.budget, 25_000_000)
  assert.equal(b.risk, 20_000)
  assert.equal(cleanBrief({ ...demo, first: 40 }).outage, false)
  for (const f of [{ last: 10001 }, { first: 123 }, { budget: '0.02' }, { vram: '2.1' }, { title: ' ' }])
    assert.throws(() => cleanBrief({ ...demo, ...f }))
})

const o = {
  id: 1,
  title: ' =SUM(2;"4")',
  paid: 100,
  budget: 1000000,
  spent: 700000,
  returned: 100000,
  reserved: 0,
  state: 'paid',
  costs: { checks: 50000, panels: 130000, fees: 20000 },
  render: { ticket: 'abc', offer: { brief: { first: 11 }, estimate: 850000 } },
}

test('Charges reconcile per job without subtracting the return twice', () => {
  const amount = totals(o)
  assert.deepEqual([amount.expense, amount.original, amount.difference], [900000, 1000000, 0])
  assert.equal(totals({ ...o, reserved: 1 }).difference, -1)
  assert.equal(totals({ ...o, state: 'declined', spent: 0, returned: 0, costs: {} }).original, 0)
  assert.equal(combine([o, o]).expense, 1800000)
  const csv = rowsCSV([o])
  assert.match(csv, /"' =SUM\(2;""4""\)"/)
  assert.match(csv, /0\.900000/)
  assert.match(csv, /0\.130000/)
})

test('Verified receipts are scoped to one run and one funded order', () => {
  const key = mark({ workspace: 'abc', run: 1 }, o)
  assert.notEqual(key, mark({ workspace: 'abc', run: 2 }, o))
  assert.notEqual(key, mark({ workspace: 'abc', run: 1 }, { ...o, render: { ticket: 'def' } }))
  const frames = Array.from({ length: 10000 }, (_, i) => ({
    state: i === 20 ? 'leased' : 'paid',
    number: i + 1,
  }))
  const seen = new Set([1, 2, 3, 4, 5, 6])
  assert.equal(sequence(frames, seen, true).length, 9993)
  assert.deepEqual(plan(frames, seen, 4, 10), [7, 8, 9, 10])
})

test('A damaged file is excluded and exactly one repeat fills a gap in 10000', async () => {
  const utf8 = new TextEncoder()
  assert.equal(crc32(utf8.encode('123456789')), 0xcbf43926)
  const files = Array.from({ length: 10000 }, (_, i) => {
    const svg = '<svg>Кадр ' + (i + 1) + '</svg>'
    return { number: i + 1, svg, checksum: crc32(utf8.encode(svg)) }
  })
  const received = new Set(
    files.filter((f, i) => checked(i === 36 ? { ...f, svg: f.svg + 'x' } : f)).map((f) => f.number),
  )
  assert.equal(received.size, 9999)
  assert.equal(received.has(37), false)
  received.add(37)
  received.add(37)
  assert.equal(received.size, 10000)
  const result = zip(files, 11)
  const view = new DataView(await result.arrayBuffer())
  assert.equal(view.getUint32(0, true), 0x04034b50)
  assert.equal(view.getUint16(view.byteLength - 12, true), 10000)
  assert.equal(view.getUint32(view.byteLength - 22, true), 0x06054b50)
  assert.throws(() => zip([files[0], files[0]], 1))
  assert.throws(() => zip([{ ...files[0], svg: 'missing' }], 1))
})
