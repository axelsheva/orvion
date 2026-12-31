// Compare browser downloads against the saved input and each strategy.
import { readFile } from 'node:fs/promises'
import assert from 'node:assert/strict'
const file = JSON.parse(await readFile('study.json', 'utf8'))
const studies = await (await fetch(new URL('api/network/studies', process.argv[2]))).json()
assert.deepEqual(
  file,
  studies.find((s) => s.id === file.id),
)
const lines = (await readFile('study.csv', 'utf8')).trim().split(/\r?\n/)
const keys = lines.shift().split(',')
assert.equal(lines.length, 3)
for (const line of lines) {
  const cells = line.split(',')
  assert.equal(keys.length, cells.length)
  const row = Object.fromEntries(keys.map((k, i) => [k, cells[i]]))
  const expected = file.rows.find((v) => v.strategy === row.strategy)
  assert.equal(+row.study_plan_seed, file.study.plan.seed)
  assert.equal(+row.invalidProviders, file.invalid)
  assert.equal(+row.rejectedResults, expected.invalid)
  assert.equal(+row.paid, expected.paid)
  assert.equal(+row.turnover, expected.turnover)
  assert.equal(+row.margin, expected.margin)
  assert.equal(+row.costs_panels, expected.costs.panels)
  assert.equal(+row.reserved, 0)
}
console.log('STUDY_EXPORT_OK', file.id, lines.length)
