// Compare compact releases with a real replay. The live fixture stores expectations separately.
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'

const exe = process.env.SIM_BINARY || './target/release/orvion-simulator'
for (const file of [
  'orvion-2b4/B201',
  'orvion-2b4/baseline',
  'orvion-2b4/control',
  'orvion-2b4/capacity',
  'orvion-w5d/orders',
  'orvion-w5d/control',
  'orvion-4al/first-job',
  'orvion-4al/entry',
  'orvion-4al/control',
]) {
  const path = fileURLToPath(new URL('../../../evidence/' + file + '.json', import.meta.url))
  const input = JSON.parse(readFileSync(path, 'utf8'))
  const actual = JSON.parse(execFileSync(exe, ['--replay', path], { encoding: 'utf8' }))
  assert.deepEqual(actual, input.record ? input.expected : input, file)
  console.log('REPLAY_OK', file, actual.rows ? actual.rows.map((row) => row.paid) : actual.stats.paid)
}
