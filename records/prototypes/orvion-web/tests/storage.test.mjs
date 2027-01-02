import test from 'node:test'
import assert from 'node:assert/strict'
import { route, readRoute, storagePages } from '../src/render/domain.js'
import {
  availability,
  deadline,
  orderById,
  risk,
  repayment,
  condition,
} from '../../orvion-simulator/ui/network/storage.js'

test('storage links retain the file without selecting a render job or a Cloud page', () => {
  assert.equal(Object.keys(storagePages).length, 5)
  for (const [page, path] of Object.entries({
    storage: '',
    storageNew: '/new',
    replicas: '/replicas/17',
    recovery: '/recovery/17',
    storageBilling: '/billing/17',
  })) {
    const hash = '#/storage' + path
    assert.equal(route(page, 17), hash)
    const decoded = readRoute(hash)
    assert.equal(decoded.page, page)
    assert.equal(decoded.job, 0)
    assert.ok(decoded.storage && !decoded.cloud)
    assert.equal(decoded.file, path.endsWith('17') ? 17 : 0)
  }
  assert.equal(readRoute(route('storage', 0, { file: 17 })).file, 17)
  assert.equal(readRoute('#/workspace/billing/17').job, 17)
  assert.equal(readRoute('#/workspace/replicas/17').page, 'overview')
  assert.equal(readRoute('#/storage/cloud').page, 'storage')
  assert.equal(readRoute('#/storage/recovery/999999999').file, -1)
  assert.equal(readRoute('#/storage/replicas/1.1').file, -1)
  assert.equal(readRoute('#/storage/replicas/0').file, -1)
  assert.equal(readRoute('#/storage/recovery/1/wrong').file, -1)
  assert.equal(readRoute('#/cloud/data').page, 'data')
})

test('unavailable, damaged and expired files never count as usable replicas', () => {
  const good = { missing: [], removed: false, corrupt: false }
  const lost = { ...good, removed: true }
  const damaged = { ...good, corrupt: true }
  const o = {
    id: 1,
    phase: 'active',
    interval: 2,
    intervals: 4,
    replicas: [lost, good],
    funded: 960000,
    held: 720000,
    earnings: [120000, 120000],
  }
  assert.equal(availability(o), 1)
  assert.equal(availability({ ...o, replicas: [lost, damaged] }), 0)
  assert.equal(availability({ ...o, replicas: [good, { ...good, missing: [3] }] }), 1)
  assert.equal(availability({ ...o, phase: 'closed' }), 0)
  assert.equal(condition(o, 1)[1], 'green')
  assert.equal(orderById([o, { ...o, id: 2 }], 0).id, 2)
  assert.equal(orderById([o], 2), undefined)
  assert.equal(orderById([], 0), undefined)
  assert.match(deadline({ ...o, cancelled: true }), /2/)
  assert.match(deadline(o), /4/)
  assert.match(deadline({ ...o, phase: 'disputed' }), /ответ/)
  assert.doesNotMatch(deadline({ ...o, phase: 'closed' }), /До /)
  assert.equal(repayment(o, 120000), 480000)
  assert.equal(repayment({ ...o, phase: 'closed', returned: 600000 }, 120000), 600000)
})

test('the samples are without replacement and independent from full recovery', () => {
  assert.equal(risk(0), 0)
  assert.equal(risk(1).toFixed(2), '11.72')
  assert.equal(risk(26).toFixed(2), '96.74')
  assert.equal(risk(256), 100)
})
