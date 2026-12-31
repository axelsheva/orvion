// Reproduce the 0.3 control in the 0.4 engine, then change only the seed.
// Each call obeys the interactive work limit. stdout is CSV, stderr reports progress.
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { tmpdir } from 'node:os'

const exe = process.env.SIM_BINARY || './target/release/orvion-simulator'
const load = (task) =>
  JSON.parse(readFileSync(new URL('../../../evidence/' + task + '/control.json', import.meta.url), 'utf8'))
const baseline = load('orvion-4al')
const legacy = load('orvion-w5d')
assert.deepEqual(baseline.research.policies.study, legacy.study)
const input = structuredClone(baseline.research)
const start = legacy.study.plan.seed
const rows = []
const temp = mkdtempSync(join(tmpdir(), 'orvion-access-'))
const path = join(temp, 'input.json')
try {
  for (let seed = start; seed < start + 20; seed++) {
    input.policies.study.plan.seed = seed
    writeFileSync(path, JSON.stringify({ research: input }))
    const actual = JSON.parse(execFileSync(exe, ['--replay', path]))
    assert.deepEqual(actual.research, input)
    assert.deepEqual(
      actual.rows.map((r) => r.strategy),
      ['queue', 'price', 'value', 'adaptive', 'entry'],
    )
    if (seed === start) {
      assert.deepEqual(actual, baseline)
      assert.deepEqual(
        actual.rows.slice(0, 3).map(({ seed, access, ...row }) => row),
        legacy.rows,
      )
    }
    for (const { access: a, costs: c, series, assigned, ...r } of actual.rows) {
      assert.equal(r.seed, seed)
      assert.equal(r.frames, 100000)
      assert.equal(r.paid + r.unfilled, r.frames)
      assert.equal(r.turnover + c.checks + c.panels + c.fees + r.refund, r.budget)
      assert.equal(r.reserved, 0)
      assert.equal(a.novices, 200)
      assert.ok(
        a.novices >= a.eligible &&
          a.eligible >= a.assigned &&
          a.assigned >= r.entrants &&
          r.entrants >= a.tenth,
      )
      assert.ok(a.leader <= a.topTenOperators && a.topTenOperators <= r.turnover)
      const { assigned: firstAssigned, ...access } = a
      rows.push({
        ...r,
        ...access,
        ...c,
        spent: r.budget - r.refund,
        firstAssigned,
        framesAssigned: assigned,
      })
    }
    console.error('seed', seed, actual.rows.map((r) => r.entrants).join(' '))
  }
  console.log(Object.keys(rows[0]).join(','))
  for (const row of rows) console.log(Object.values(row).join(','))
  for (const strategy of new Set(rows.map((r) => r.strategy))) {
    const group = rows.filter((r) => r.strategy === strategy)
    const mean = (k) => group.reduce((total, r) => total + r[k], 0) / group.length
    console.error(
      strategy,
      Object.fromEntries(
        ['firstAssigned', 'entrants', 'tenth', 'retries', 'unfilled', 'spent'].map((k) => [k, mean(k)]),
      ),
    )
  }
} finally {
  rmSync(temp, { recursive: true, force: true })
}
