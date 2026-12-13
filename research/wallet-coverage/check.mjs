// SPDX-License-Identifier: MIT
import { strict as assert } from 'node:assert'
import { readFileSync } from 'node:fs'
import { pathToFileURL } from 'node:url'
import { resolve as path } from 'node:path'
import { pack, resolve } from './wire.mjs'

const load = file => JSON.parse(readFileSync(file))
const { reviewResolvedLockMessage: review } = await import(pathToFileURL(path(process.argv[2], 'src/index.ts')))
const mixed = load('../resolved-coverage/mixed.json')
const { issued, redeemed, rejected } = mixed.mixed
let count = 0
for (const [label, {tx}] of [['mint',issued],['burn',redeemed],['reversed',rejected[4]]]) {
  const packed = pack(tx)
  const cells = resolve(tx, [mixed.deployment,issued])
  for (const {trace} of load('../resolved-coverage/' + label + '-coverage.json')) {
    const { lock_hash, profile } = trace.coverage
    const owner = Buffer.from(lock_hash, 'hex')
    assert.deepEqual(review(packed, cells, owner, profile), trace, label)
    count++
  }
}
assert.equal(count,5)
const study = load('../segment-coverage/signed.json')
const owners = load('owners.json')
const rows = readFileSync('../segment-coverage/coverage.jsonl','utf8').trim().split('\n').map(JSON.parse)
assert.equal(rows.length,20)
assert.equal(owners.length,rows.length)
for (const [i, row] of rows.entries()) {
  const series = i < 10 ? study.original : study.cellscript
  const record = series[['retained','suffix'].includes(row.step) ? 'settlement' : row.step]
  if (record.tx_hash) assert.equal(record.tx_hash, row.transaction)
  const packed = pack(record.tx)
  const cells = resolve(record.tx,[study.deployment,...Object.values(series)])
  const owner = Buffer.from(owners[i], 'hex')
  const result = review(packed, cells, owner, row.profile)
  assert.equal('0x'+Buffer.from(result.digest).toString('hex'),row.digest)
  assert.equal(result.descriptor,row.descriptor)
  assert.equal(result.packed_hash,row.packed)
  assert.deepEqual(result.coverage.group_inputs,row.group)
  assert.deepEqual(result.coverage.omitted_slots,row.omitted)
  assert.equal(result.coverage.updates.length,row.updates)
  const other = Buffer.from(owner)
  other[0] ^= 1
  assert.throws(() => review(packed,cells,other,row.profile))
  const changed = structuredClone(cells)
  changed[row.group[0]].out_point[0] ^= 1
  assert.throws(() => review(packed,changed,owner,row.profile))
  const profile = structuredClone(row.profile)
  profile.personalization[0] ^= 1
  const wrong = review(packed,cells,owner,profile)
  assert.notDeepEqual(wrong.digest,result.digest)
  assert.notEqual(wrong.descriptor,result.descriptor)
}
console.log('Five full Lock reviews, twenty coverage and digest records and sixty negative checks passed.')
