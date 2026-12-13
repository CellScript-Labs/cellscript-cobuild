// SPDX-License-Identifier: MIT
import { strict as assert } from 'node:assert'
import { readFileSync } from 'node:fs'
import { pack, resolve } from './wire.mjs'

const {row,before,after,payment} = JSON.parse(readFileSync(process.argv[2]))
assert.equal(row.payment,payment.tx_hash)
const from = resolve(before,[payment])
const to = resolve(after,[payment])
const owner = Buffer.from(row.first.prior.coverage.lock_hash,'hex')
const other = Buffer.from(row.second.coverage.lock_hash,'hex')
const profile = row.first.prior.coverage.profile
const suffix = row.second.coverage.profile
assert.equal(profile.kind,'resolved-segment')
assert.equal(suffix.kind,'resolved-segment')
assert.deepEqual([profile.message.slot,suffix.message.slot],[1,2])
assert.deepEqual(profile.personalization,[...Buffer.from('ckb-tcob-otxhash')])
assert.deepEqual(suffix.personalization,profile.personalization)
assert.deepEqual(row.first.prior.coverage.group_inputs,[0])
assert.deepEqual(row.second.coverage.group_inputs,[1])
const reserved = Buffer.from(after.witnesses[2].slice(2),'hex').subarray(-65)
assert.equal(reserved.equals(Buffer.alloc(65)),!row.signed)
assert.equal(before.witnesses[1],after.witnesses[1])
for (const sdk of ['compiled','independent']) {
  const {reviewResolvedLockMessage: review, reviewResolvedSegmentExtension: check} =
    await import(new URL('../../target/'+sdk+'/src/index.ts',import.meta.url))
  const operation = tx => check(pack(before),from,pack(tx),to,owner,profile)
  const compared = operation(after)
  assert.deepEqual(compared,row.first)
  assert.deepEqual(review(pack(after),to,other,suffix),row.second)
  assert.notEqual(compared.prior.descriptor,compared.extended.descriptor)
  assert.deepEqual(compared.prior.digest,compared.extended.digest)
  assert.throws(() => check(pack(before),from,pack(after),to,other,profile))
  assert.throws(() => check(pack(before),from,pack(after),to,owner,suffix))
  for (const at of [32,-1]) {
    const edited = structuredClone(after)
    const first = Buffer.from(edited.witnesses[1].slice(2),'hex')
    first[at === -1 ? first.length - 1 : at] ^= 1
    edited.witnesses[1] = '0x'+first.toString('hex')
    assert.deepEqual(review(pack(edited),to,owner,profile).digest,compared.prior.digest)
    assert.throws(() => operation(edited))
  }
  const changed = structuredClone(after)
  changed.outputs_data[0] += '00'
  assert.throws(() => operation(changed))
  const deps = structuredClone(after)
  deps.cell_deps.reverse()
  assert.throws(() => operation(deps))
}
