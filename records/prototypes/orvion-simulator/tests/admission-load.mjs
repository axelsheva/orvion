// Launch an isolated server. Pass --full for 100, 1000 and 10000 paired seeds.
// Optional ORVION_EVIDENCE keeps replayable model inputs and exports.
import assert from 'node:assert/strict'
import { spawn, execFileSync } from 'node:child_process'
import { once } from 'node:events'
import { mkdtemp, writeFile, rm, mkdir } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { setTimeout as wait } from 'node:timers/promises'

const exe = process.env.SIM_BINARY || './target/release/orvion-simulator'
const full = process.argv.includes('--full')
const temp = await mkdtemp(join(tmpdir(), 'orvion-series-'))
const out = process.env.ORVION_EVIDENCE || temp
await mkdir(out, { recursive: true })
let child, base, workspace, series, state
const post = (body) => ({
  method: 'POST',
  headers: { 'content-type': 'application/json' },
  body: JSON.stringify(body),
})
async function call(path, body, status = 200) {
  const r = await fetch(base + path, body && post(body))
  const result = await r.json()
  assert.equal(r.status, status, result.message || path)
  return result
}
async function boot() {
  child = spawn(exe, ['--port', '0', '--state', join(temp, 'network.json')], {
    stdio: ['ignore', 'pipe', 'inherit'],
  })
  base = await new Promise((resolve, reject) => {
    child.once('error', reject)
    child.once('exit', () => reject(new Error('Simulator exited before launch')))
    child.stdout.once('data', (s) => resolve(s.toString().trim() + 'api/network/'))
  })
  state = await call('state')
  workspace = state.workspace
  series = await call('series')
}
async function shutdown() {
  if (child && child.exitCode === null && child.signalCode === null) {
    const done = once(child, 'exit')
    child.kill('SIGKILL')
    await done
  }
}
async function control(type, sweep, error = false, role = 'simulator') {
  const next = await call(
    'series/control',
    { workspace, revision: series.revision, role, action: { type, sweep } },
    error ? 409 : 200,
  )
  if (!error) series = next
}
async function until(test) {
  const start = performance.now()
  while (!test(series)) {
    if (series.error) throw Error(series.error)
    assert.ok(performance.now() - start < 600_000, 'Timed out')
    await wait(90)
    series = await call('series')
  }
}
async function replay(input) {
  const file = join(temp, 'export.json')
  await writeFile(file, JSON.stringify(input))
  return JSON.parse(execFileSync(exe, ['--replay', file], { maxBuffer: 128 * 1024 * 1024 }))
}
async function verify(name = 'series-' + series.sweep.seeds) {
  const file = 'series/' + series.id + '/'
  const data = await call(file + 'json')
  assert.equal(data.count, series.count)
  assert.equal(data.rows.length, data.count)
  const response = await fetch(base + file + 'csv')
  assert.equal(response.status, 200)
  const csv = await response.text()
  const [header, ...rows] = csv.trimEnd().split('\n')
  const fields = header.split(',')
  assert.equal(fields.length, new Set(fields).size)
  assert.equal(rows.length, data.count)
  const seen = new Set()
  const groups = data.groups.map(() => [])
  for (const [i, row] of data.rows.entries()) {
    const { seed, variant, stats: m } = row
    assert.equal(seed, (data.sweep.spec.seed + Math.floor(i / groups.length) * data.stride) >>> 0)
    assert.equal(variant, i % groups.length)
    seen.add(variant + '-' + seed)
    groups[variant].push(m)
    const spec = data.groups[variant].spec
    assert.equal(m.paid, spec.orders * 100)
    assert.equal(m.reserved, m.returned + m.payments + m.charges)
    if (['risk', 'hybrid'].includes(spec.rule)) assert.ok(m.worstRisk <= spec.risk)
    const cols = rows[i].split(',')
    assert.equal(cols.length, fields.length)
    for (const [key, v] of Object.entries({ ...spec, seed, variant, ...m })) {
      assert.equal(cols[fields.indexOf(key)], String(v), key)
    }
  }
  assert.equal(seen.size, data.count)
  for (const [i, g] of data.groups.entries()) {
    const metrics = groups[i]
    assert.equal(g.count, metrics.length)
    assert.equal(g.all, metrics.filter((m) => m.reached === g.spec.honest).length)
    assert.equal(g.timely, metrics.filter((m) => m.worst <= 20).length)
    assert.equal(g.affordable, metrics.filter((m) => m.worstRisk <= g.spec.risk).length)
    assert.equal(
      g.passed,
      metrics.filter((m) => m.reached === g.spec.honest && m.worst <= 20 && m.worstRisk <= g.spec.risk)
        .length,
    )
    for (const [what, key] of [
      ['reach', 'reached'],
      ['risk', 'worstRisk'],
      ['losses', 'missed'],
      ['leases', 'worst'],
      ['price', null],
    ]) {
      const sorted = metrics
        .map((m) => (key ? m[key] : Math.floor((m.payments + m.charges) / m.paid)))
        .sort((a, b) => a - b)
      for (const [p, name] of [
        [5, 'p05'],
        [50, 'median'],
        [95, 'p95'],
        [99, 'p99'],
        [100, 'max'],
      ]) {
        assert.equal(g[what][name], sorted[Math.ceil((p * g.count) / 100) - 1])
      }
    }
  }
  const worst = data.groups[0].worst[0]
  const input = { admission: { ...data.groups[0].spec, seed: worst.seed }, order: 1 }
  const checked = await replay(input)
  assert.deepEqual(checked.stats, worst.stats)
  assert.deepEqual(checked.trial, (await call('admission', { spec: input.admission, order: 1 })).trial)
  if (full || data.count <= 7000) {
    const result = await replay(data)
    assert.deepEqual(
      result.rows,
      data.rows.map((r) => r.stats),
    )
  }
  await writeFile(join(out, name + '.json'), JSON.stringify(data))
  await writeFile(join(out, name + '.csv'), csv)
  await writeFile(join(out, name + '-worst.json'), JSON.stringify(input, null, 2) + '\n')
}
try {
  await boot()
  const initial = await call('admission', { order: 1 })
  const { spec, comparison } = initial
  const rules = comparison.map((c) => c.rule)
  assert.deepEqual(rules, ['j1', 'random', 'ready', 'adaptive', 'progressive', 'risk', 'hybrid'])
  assert.equal(comparison[0].stats.reached, 15)
  const controlInput = { admission: spec, order: 1 }
  const result = await replay(controlInput)
  assert.deepEqual(result.stats, comparison[0].stats)
  assert.deepEqual(result.trial, initial.trial)
  assert.deepEqual(result.outcomes, initial.outcomes)
  assert.equal(result.outcomes.filter((row) => !row.includes('paid')).length, 5)
  await writeFile(join(out, 'baseline.json'), JSON.stringify({ ...controlInput, comparison }, null, 2) + '\n')
  await call('admission', { spec, order: 101 }, 409)
  const plan = { spec, seeds: 1000, axes: [], rules }
  await control('start', { ...plan, seeds: 10001 }, true)
  await control(
    'start',
    { ...plan, seeds: 10000, axes: [{ parameter: 'slots', start: 10, end: 20, step: 10 }] },
    true,
  )
  await control('start', plan, true, 'web')
  await control('start', plan)
  await control('start', plan, true)
  await until((s) => s.count > 0)
  await control('pause')
  assert.equal(series.status, 'paused')
  const paused = series
  await shutdown()
  await boot()
  assert.deepEqual(series, paused)
  await control('resume')
  await until((s) => s.count > paused.count)
  const before = series.count
  await shutdown()
  await boot()
  assert.equal(series.status, 'paused')
  assert.ok(series.count >= before)
  await control('resume')
  await until((s) => s.status === 'complete')
  await verify()
  console.log(
    JSON.stringify({
      check: 'resume',
      paused: paused.count,
      killedAt: before,
      total: series.count,
      unique: true,
      identical: true,
    }),
  )
  assert.equal(series.groups[0].reach.sum, 12659)
  assert.equal(series.groups[0].all, 0)
  await control('start', plan)
  await until((s) => s.count > 0)
  await control('stop')
  assert.equal(series.status, 'stopped')
  await wait(200)
  assert.deepEqual(await call('series'), series)
  await control('resume', undefined, true)
  await control('start', {
    spec,
    rules: ['risk', 'hybrid'],
    seeds: 100,
    axes: [
      { parameter: 'workers', start: 4, end: 5, step: 1 },
      { parameter: 'risk', start: 0, end: 200000, step: 100000 },
    ],
  })
  await until((s) => s.status === 'complete')
  await verify('pressure')
  assert.equal(series.count, 1200)
  for (const g of series.groups) {
    assert.equal(g.affordable, 100)
    if (!g.spec.risk) {
      assert.equal(g.reach.max, 0)
      assert.equal(g.timely, g.spec.workers === 4 ? 0 : 100)
      assert.equal(g.leases.max, Math.ceil(100 / g.spec.workers))
    }
  }
  const results = []
  for (const seeds of full ? [100, 1000, 10000] : [100]) {
    const times = []
    const start = performance.now()
    let rss = 0
    await control('start', { ...plan, seeds })
    while (series.status === 'running') {
      const sent = performance.now()
      const latest = await call('state')
      times.push(performance.now() - sent)
      assert.equal(latest.revision, state.revision)
      assert.deepEqual(latest.summary.balance, state.summary.balance)
      rss = Math.max(
        rss,
        Number(
          execFileSync('ps', ['-o', 'rss=', '-p', String(child.pid)])
            .toString()
            .trim(),
        ),
      )
      await wait(120)
      series = await call('series')
      assert.ok(performance.now() - start < 600_000)
    }
    assert.equal(series.status, 'complete')
    assert.equal(series.count, seeds * 7)
    const seconds = (performance.now() - start) / 1000
    await verify()
    times.sort((a, b) => a - b)
    const row = {
      seeds,
      seconds,
      rows: series.count,
      peakSampleKiB: rss,
      polls: times.length,
      stateP95ms: times[Math.ceil(times.length * 0.95) - 1],
      stateMaxMs: times.at(-1),
    }
    console.log(JSON.stringify(row))
    results.push({
      ...row,
      groups: series.groups.map(({ worst, histogram, ...g }) => ({
        ...g,
        histogram,
        worstSeed: worst[0].seed,
      })),
    })
  }
  await writeFile(join(out, 'measurements.json'), JSON.stringify(results, null, 2) + '\n')
} finally {
  await shutdown()
  await rm(temp, { recursive: true, force: true })
}
