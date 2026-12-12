// SPDX-License-Identifier: MIT
// The SDK encodes only the entry payload. Placement and authorization are explicit.
import assert from 'node:assert/strict'
const [recipient, operation, builder = 'native'] = process.argv.slice(2)
assert.ok(['native', 'stream'].includes(builder))
const {encodeEntryWitness} = await import(`../target/${builder}-sdk/src/index.ts`)
assert.match(recipient, /^0x[0-9a-f]{64}$/)
assert.ok(['1', '2'].includes(operation))
const encode = args => encodeEntryWitness('action', 'verify', args)
const bytes = encode([recipient, Number(operation)])
assert.throws(() => encode([recipient]))
assert.throws(() => encode([recipient, -1]))
assert.throws(() => encode([recipient, 4294967296]))
assert.throws(() => encode([recipient.slice(0, -2), 1]))
assert.equal(bytes.length, 44)
process.stdout.write(Buffer.from(bytes))
