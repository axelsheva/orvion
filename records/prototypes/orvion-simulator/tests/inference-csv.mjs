import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
const text = await readFile(process.argv[2], 'utf8')
const rows = text.trim().split(/\r?\n/)
assert.equal(rows.length, 3)
assert.deepEqual(
  rows
    .slice(1)
    .map((row) => row.split(';')[0])
    .sort(),
  ['B201', 'B205'],
)
assert.doesNotMatch(text, /Lyra|I001|Инференс|Cloud|Atlas\.rgba|shop/i)
