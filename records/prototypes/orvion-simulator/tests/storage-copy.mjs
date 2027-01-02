// Check the actual Desktop export after corruption and expiry, independently
// of the server digest and the UI. This test never reads a customer file.
import { createHash } from 'node:crypto'
import { createReadStream } from 'node:fs'
import { stat } from 'node:fs/promises'
import assert from 'node:assert/strict'

const path = process.argv[2]
assert.equal((await stat(path)).size, 256 * 1024 * 1024)
const expected = createHash('sha256')
for (let part = 0; part < 256; part++) {
  for (const green of [110, 140]) {
    expected.update(Buffer.alloc(8192 * 16 * 4, Buffer.from([part, green, 255 - part, 255])))
  }
}
const actual = createHash('sha256')
for await (const bytes of createReadStream(path)) actual.update(bytes)
const original = expected.digest('hex')
assert.equal(actual.digest('hex'), original)
console.log('STORAGE_COPY_OK', original)
