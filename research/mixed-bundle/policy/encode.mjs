// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict'
import { encodeEntryWitness, createPolicyWitnessRecord, encodePolicyWitnessBundle as bundle }
  from '../../../target/policy/sdk/src/index.ts'

import { readFileSync } from 'node:fs'
import { bind } from './bind.mjs'

const [before, after, code] = process.argv.slice(2)
bind(JSON.parse(readFileSync(new URL('../../../target/policy/sdk/cellscript-builder-manifest.json', import.meta.url), 'utf8')), code)
const record = (hash, action) => {
  assert.match(hash, /^0x[0-9a-f]{64}$/)
  const key = Buffer.from(hash.slice(2), 'hex')
  const bytes = encodeEntryWitness('action', action, [8193])
  assert.equal(Buffer.from(bytes).toString('hex'), '435341524776310001200000')
  return createPolicyWitnessRecord(action, key, bytes)
}
const burn = before && record(before, 'burn')
const mint = after && record(after, 'mint')
const records = [burn, mint].filter(Boolean)
const bytes = bundle(records)
assert.deepEqual(bytes, bundle(records.toReversed()))
assert.throws(() => bundle([records[0], records[0]]), /Duplicate policy/)
assert.throws(() => record(before || after, 'retired'))
assert.equal(bytes.length, records.length === 1 ? 89 : 166)
process.stdout.write(Buffer.from(bytes))
