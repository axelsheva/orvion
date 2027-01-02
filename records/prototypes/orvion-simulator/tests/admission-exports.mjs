import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
const load = (file) => JSON.parse(readFileSync(file, 'utf8'))
const replay = (file) =>
  JSON.parse(execFileSync(process.argv[2], ['--replay', file], { maxBuffer: 8 * 1024 * 1024 }))
const single = load('trial.json')
const run = load('series.json')
assert.deepEqual(replay('trial.json').stats, single.stats)
const record = replay('trial.json')
assert.deepEqual(record.trial, single.trial)
assert.deepEqual(record.outcomes, single.outcomes)
assert.equal(record.outcomes.filter((row) => !row.includes('paid')).length, 5)
assert.equal(run.rows.length, 700)
assert.deepEqual(
  replay('series.json').rows,
  run.rows.map((r) => r.stats),
)
assert.equal(readFileSync('series.csv', 'utf8').trim().split('\n').length, 701)
console.log('ADMISSION_EXPORT_OK')
