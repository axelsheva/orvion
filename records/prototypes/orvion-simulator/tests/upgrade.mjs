// Run against two packaged versions. No user state or fixed port.
import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { once } from 'node:events'
import { mkdtemp, readFile, copyFile, link, rm } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { randomUUID } from 'node:crypto'
const [older, current, format = '2'] = process.argv.slice(2)
assert.ok(older && current, 'Pass paths to the prior and current binaries')
const temp = await mkdtemp(join(tmpdir(), 'orvion-copy-'))
const path = join(temp, 'live.json')
let child, url
async function boot(exe, file) {
  child = spawn(exe, ['--port', '0', '--state', file], { stdio: ['ignore', 'pipe', 'inherit'] })
  url = await new Promise((resolve, reject) => {
    child.once('error', reject)
    child.once('exit', () => reject(new Error('Could not reopen the copied state')))
    child.stdout.once('data', (line) => resolve(line.toString().trim() + 'api/network/'))
  })
  return get('state')
}
async function stop() {
  if (!child || child.exitCode !== null || child.signalCode !== null) return
  const done = once(child, 'exit')
  child.kill('SIGKILL')
  await done
}
async function get(key) {
  const r = await fetch(url + key)
  assert.ok(r.ok, key)
  return r.json()
}
async function act(s, action, requestId = randomUUID()) {
  const r = await fetch(url + 'commands', {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({
      workspace: s.workspace,
      run: s.run,
      version: s.version,
      role: 'simulator',
      action,
      requestId,
    }),
  })
  assert.equal(r.status, 200)
  return r.json()
}
async function confirmPanel(service = 'render') {
  const send = async (role, action) => {
    const reply = await fetch(url + 'panel', {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ role, client: 'upgrade-test', action }),
    })
    assert.equal(reply.status, 200)
    return reply.json()
  }
  const { code } = await send('desktop', { type: 'issue' })
  const { workspace, run, serial } = await send('web', { type: 'pair', code })
  const web = (action) => send('web', { ...action, workspace, run, serial })
  const brief = {
    title: 'Мост',
    scene: 'bridge',
    blender: '4.3',
    first: 1,
    count: 100,
    resolution: 1080,
    vram: 8,
    deadline: 3600,
    budget: 25000000,
    risk: 20000,
    outage: true,
  }
  let intent
  if (service === 'inference') {
    const quote = await web({ type: 'inferenceQuote', terms: { kind: 'launch', model: 'lyra', seed: 42 } })
    intent = await web({ type: 'inferencePropose', quote, intent: randomUUID() })
  } else if (service === 'storage') {
    intent = await web({
      type: 'storagePropose',
      terms: { kind: 'place', intervals: 2 },
      epoch: 0,
      intent: randomUUID(),
    })
  } else if (service === 'cloud') {
    const spec = {
      replicas: 3,
      image: 1,
      apiRate: 30000,
      cpu: 500,
      memory: 512,
      dbCpu: 1000,
      dbMemory: 2048,
      regions: ['north', 'west', 'east'],
      disk: 20,
      port: 3000,
      browser: true,
      check: true,
      startExtra: 0,
      cap: 120000000,
    }
    intent = await web({
      type: 'cloudPropose',
      change: { kind: 'deploy', spec, funding: 120000000 },
      epoch: 0,
    })
  } else {
    const trial = []
    for (let n = 0; n < 2; n++) trial.push((await web({ type: 'trial', brief })).trial)
    const { offers } = await web({ type: 'estimate', brief })
    intent = await web({ type: 'propose', intent: randomUUID(), offer: offers[1], trial })
  }
  const result = await send('desktop', {
    type: 'decide',
    ticket: intent.pending.ticket,
    ...(service === 'storage' ? { file: 'atlas' } : {}),
    ...(service === 'inference'
      ? { consent: { choice: { sample: 'brief', mode: 'encrypted' }, skipTrial: true, confirmed: true } }
      : {}),
    accept: true,
    workspace,
    run,
    serial: intent.serial,
  })
  assert.equal(result.receipt.status, 'accepted')
  return result.receipt.ticket
}

try {
  const old = await act(await boot(older, path), { type: 'step' })
  const original = await get('report/' + old.run)
  await stop()
  const before = await readFile(path)
  assert.equal(JSON.parse(before).format, Number(format))
  const imported = await boot(current, path)
  assert.deepEqual(imported.summary, old.summary)
  assert.deepEqual(await readFile(path), before)
  await stop()
  const first = await boot(current, path)
  const request = { type: 'compare', spec: (await get('market')).presets[0] }
  const id = randomUUID()
  const ticket = format === '5' ? await confirmPanel() : null
  if (!ticket) await act(first, request, id)
  await stop()
  const backup = path + '.v' + format + '.bak'
  assert.deepEqual(await readFile(backup), before)
  assert.equal(JSON.parse(await readFile(path)).format, ticket ? 6 : 5)
  const reopened = await boot(current, path)
  if (ticket) {
    const job = reopened.net.orders.at(-1)
    assert.equal(job.render.ticket, ticket)
    assert.equal(job.reserved, job.budget)
    assert.deepEqual(
      (await get('report/' + old.run)).events.slice(0, original.events.length),
      original.events,
    )
  } else {
    await act(first, request, id)
    assert.equal((await get('studies')).length, 1)
    assert.deepEqual((await get('report/' + old.run)).events, original.events)
  }
  await stop()
  const copy = join(temp, 'restore.json')
  await copyFile(backup, copy)
  assert.deepEqual(await boot(older, copy), old)
  assert.deepEqual(await get('report/' + old.run), original)
  await stop()
  // Recreate the state after keep_legacy and before the atomic rename.
  // The old file and its hard link must also allow a direct upgrade to format 6.
  const resume = join(temp, 'interrupted.json')
  const retained = resume + '.v' + format + '.bak'
  await copyFile(backup, resume)
  await link(resume, retained)
  const outstanding = await boot(current, resume)
  assert.deepEqual(outstanding.summary, old.summary)
  const accepted = await confirmPanel()
  await stop()
  assert.deepEqual(await readFile(retained), before)
  assert.equal(JSON.parse(await readFile(resume)).format, 6)
  const restored = await boot(current, resume)
  assert.equal(restored.net.orders.length, old.net.orders.length + 1)
  assert.equal(restored.net.orders.at(-1).render.ticket, accepted)
  assert.deepEqual((await get('report/' + old.run)).events.slice(0, original.events.length), original.events)
  await stop()
  const cloud = join(temp, 'cloud.json')
  const previous = cloud + '.v' + format + '.bak'
  await copyFile(backup, cloud)
  await link(cloud, previous)
  assert.deepEqual((await boot(current, cloud)).summary, old.summary)
  await confirmPanel('cloud')
  await stop()
  assert.deepEqual(await readFile(previous), before)
  assert.equal(JSON.parse(await readFile(cloud)).format, 7)
  const app = await boot(current, cloud)
  assert.equal(app.cloud.revision, 1)
  assert.equal(app.cloud.ready, 0)
  assert.equal(app.net.customers[0].available, old.net.customers[0].available - 120000000)
  // Compare both sets of orders in the current schema. Older binaries omit cost fields.
  assert.deepEqual(app.net.orders, imported.net.orders)
  assert.deepEqual((await get('report/' + old.run)).events, original.events)
  await stop()
  const storage = join(temp, 'storage.json')
  await copyFile(backup, storage)
  assert.deepEqual((await boot(current, storage)).summary, old.summary)
  await confirmPanel('storage')
  await stop()
  assert.deepEqual(await readFile(storage + '.v' + format + '.bak'), before)
  assert.equal(JSON.parse(await readFile(storage)).format, 8)
  const stored = await boot(current, storage)
  assert.equal(stored.storage.totals.held, 480000)
  assert.equal(stored.net.customers[0].available, old.net.customers[0].available - 480000)
  assert.deepEqual(stored.net.orders, imported.net.orders)
  assert.deepEqual((await get('report/' + old.run)).events, original.events)
  await stop()
  const inference = join(temp, 'inference.json')
  await copyFile(backup, inference)
  assert.deepEqual((await boot(current, inference)).summary, old.summary)
  await confirmPanel('inference')
  await stop()
  assert.deepEqual(await readFile(inference + '.v' + format + '.bak'), before)
  assert.equal(JSON.parse(await readFile(inference)).format, 9)
  const run = await boot(current, inference)
  assert.equal(run.inference.totals.held, 10000000)
  assert.equal(run.net.customers[0].available, old.net.customers[0].available - 10000000)
  assert.deepEqual(run.net.orders, imported.net.orders)
  assert.deepEqual((await get('report/' + old.run)).events, original.events)
  await stop()
  await copyFile(previous, copy)
  assert.deepEqual(await boot(older, copy), old)
  console.log('VERSION_RESTORE_OK', old.net.time, original.events.length, 'direct', format, '-> 6, 7, 8, 9')
} finally {
  await stop()
  await rm(temp, { recursive: true, force: true })
}
