import { test } from 'node:test'
import assert from 'node:assert/strict'
import { example, readShop, manifest, MAX_BYTES, decodeFile, checkExport } from '../src/cloud/shop.js'
import { crc32 } from '../src/render/archive.js'
import { route, readRoute } from '../src/render/domain.js'

test('five Cloud deep links survive navigation without becoming render job IDs', () => {
  for (const [page, href] of Object.entries({
    cloud: '#/cloud',
    deploy: '#/cloud/deploy',
    plan: '#/cloud/plan',
    services: '#/cloud/services',
    data: '#/cloud/data',
  })) {
    assert.equal(route(page), href)
    assert.equal(readRoute(href).page, page)
    assert.equal(readRoute(href).job, 0)
  }
})

test('shop documents round-trip without numeric rounding or unexpected fields', () => {
  const source = manifest(example)
  assert.deepEqual(readShop(source), example)
  const edited = {
    ...example,
    replicas: 5,
    cap: 124000901,
    cpu: 1500,
    dbCpu: 2500,
    dbMemory: 8000,
    disk: 64,
    port: 4000,
    image: 2,
    regions: ['east'],
    startExtra: 120,
    browser: false,
    check: false,
  }
  assert.deepEqual(readShop(manifest(edited)), edited)
  for (const value of [2, 6, 3.5]) {
    assert.throws(() => readShop(source.replace('replicas: 3', 'replicas: ' + value)), /replicas/)
  }
  for (const s of [
    source + 'name: shadow',
    source + 'unknown: false',
    source.replace('name: shop', 'name: &ref shop'),
    source.replace('name: shop', 'name: *ref'),
    source.replace('version: 1', 'version: 2'),
    source.replace('sha256:', 'tag:'),
    source.replace('db_url', 'db_url=fake-value'),
    source + '---\nname: shop',
    source.replace('data', 'bad'),
    source.replace('cpu_millis: 500', 'cpu_millis: 0'),
    source.replace('port: 3000', 'port: 65536'),
    source.replace('max_orv: "120"', 'max_orv: 120.1234567'),
  ]) {
    assert.throws(() => readShop(s), Error)
  }
})

test('YAML import validates UTF-8 bytes, including a multibyte character on the edge', async () => {
  const text = manifest(example) + '# Я'
  const count = new TextEncoder().encode(text).byteLength
  const limit = text + ' '.repeat(MAX_BYTES - count)
  assert.deepEqual(readShop(limit), example)
  assert.deepEqual(readShop(limit.slice(0, -1)), example)
  assert.throws(() => readShop(limit + ' '), /32/)
  assert.equal(await decodeFile(new Blob([limit])), limit)
  await assert.rejects(decodeFile(new Blob([limit + ' '])), /32/)
  await assert.rejects(decodeFile(new Blob([Uint8Array.of(255)])), /UTF-8/)
})
test('a downloaded checkpoint must match the current volume and its checksum', () => {
  const payload = JSON.stringify({ app: 'shop', volume: 'data', checkpoint: 600, mock: true, generation: 1 })
  const c = { writes: 600, generation: 1 }
  const envelope = { payload, crc32: crc32(new TextEncoder().encode(payload)).toString(16).padStart(8, '0') }
  assert.equal(checkExport(envelope, c).checkpoint, 600)
  assert.throws(() => checkExport({ ...envelope, payload: payload + ' ' }, c), /сумм/)
  assert.throws(() => checkExport(envelope, { ...c, writes: 601 }), /точк/)
})
