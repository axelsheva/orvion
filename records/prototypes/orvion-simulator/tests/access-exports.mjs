// Compare both kinds of browser export with the journal and a separate CLI replay.
import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { execFileSync } from 'node:child_process'

const url = new URL('api/network/research', process.argv[2])
const saved = await (await fetch(url)).json()
const binary = process.argv[3]
for (const name of ['admission', 'access']) {
  const file = name + '.json'
  const record = JSON.parse(await readFile(file, 'utf8'))
  const { id, parent, ...result } = record
  assert.deepEqual(
    record,
    saved.find((r) => r.id === id),
  )
  assert.deepEqual(JSON.parse(execFileSync(binary, ['--replay', file])), result)
  const lines = (await readFile(name + '.csv', 'utf8')).trim().split(/\r?\n/)
  const keys = lines.shift().split(',')
  assert.equal(new Set(keys).size, keys.length)
  const expected = record.rows || record.probe.rounds
  assert.equal(lines.length, expected.length)
  for (const [i, line] of lines.entries()) {
    const fields = line.split(',')
    assert.equal(fields.length, keys.length)
    const row = Object.fromEntries(keys.map((key, j) => [key, fields[j]]))
    assert.equal(Number(row.id), id)
    assert.equal(row.parent, String(parent ?? ''))
    for (const [key, val] of Object.entries(expected[i])) {
      if (typeof val !== 'object') assert.equal(row[key], String(val))
    }
    if (record.rows) {
      assert.equal(Number(row.input_policies_trust_prior), record.research.policies.trust.prior)
      assert.equal(Number(row.access_assigned), expected[i].access.assigned)
      assert.equal(Number(row.access_tenth), expected[i].access.tenth)
      assert.equal(Number(row.costs_fees), expected[i].costs.fees)
    } else {
      assert.equal(row.input_probe_onePerOwner, 'true')
      assert.equal(Number(row.probe_reached), record.probe.reached)
    }
  }
  console.log('ACCESS_EXPORT_OK', name, id, lines.length)
}
