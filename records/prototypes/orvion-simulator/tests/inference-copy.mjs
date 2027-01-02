import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'

const data = JSON.parse(await readFile(process.argv[2], 'utf8'))
assert.deepEqual(Object.keys(data).sort(), ['attempt', 'order', 'passport', 'tokens', 'unit'])
assert.deepEqual([data.order, data.unit, data.attempt], [1, 10, 2])
assert.deepEqual(data.passport, { model: 'lyra', seed: 42 })
assert.equal(data.tokens.length, 512)
assert.deepEqual(data.tokens.slice(-3), [328, 715, 416])
