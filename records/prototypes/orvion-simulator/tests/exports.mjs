// Compare the two downloads from the browser to the original archived run.
import { readFile } from 'node:fs/promises'
import assert from 'node:assert/strict'

const report = JSON.parse(await readFile('run.json', 'utf8'))
const lines = (await readFile('run.csv', 'utf8')).trim().split(/\r?\n/)
const archived = await (
  await fetch(new URL('api/network/report/' + report.record.id, process.argv[2]))
).json()
assert.deepEqual(report, archived)
assert.equal(lines.shift(), 'event,second,kind,job_id,unit_id,node_id,attempt_id,micro_orv')
assert.equal(lines.length, report.events.length)
for (const [i, e] of report.events.entries()) {
  assert.equal(lines[i], [i + 1, e.time, e.kind, e.job, e.frame, e.node, e.attempt, e.amount].join(','))
}
const payments = report.events.filter((e) => e.kind === 'payment')
assert.equal(payments.length, 60)
assert.equal(new Set(payments.map((e) => e.frame)).size, 60)
assert.equal(report.balance.reserved, 0)
assert.equal(
  payments.reduce((sum, e) => sum + e.amount, 0),
  report.balance.paid,
)
assert.equal(report.balance.returned + report.balance.paid, 12_000_000)
console.log('NETWORK_EXPORT_OK', lines.length, 'events', payments.length, 'payments')
