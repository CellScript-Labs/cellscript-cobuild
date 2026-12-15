// SPDX-License-Identifier: MIT
// Connect the post-signing wallet records to the independent group replay.
import {readFileSync} from 'node:fs'
import {join} from 'node:path'
import assert from 'node:assert/strict'
const read = name => readFileSync(join(process.env.RUN_DIR, name), 'utf8')
const rows = name => read(name + '.jsonl').trim().split('\n').map(line => JSON.parse(line))
const report = JSON.parse(read('signed.json'))
const coverage = rows('coverage')
const dispatch = rows('dispatch')
assert.equal(coverage.length, 20)
assert.equal(dispatch.length, 4)
const txs = new Set()
for (const [index, arm] of [report.original, report.cellscript].entries()) {
  const [before, after] = dispatch.slice(2 * index, 2 * index + 2)
  assert.equal(before.payment, arm.payment.tx_hash)
  assert.equal(after.payment, arm.payment.tx_hash)
  assert.equal(arm.prefix.tx.inputs.length, 1)
  assert.equal(arm.settlement.tx.inputs.length, 2)
  assert.equal(arm.settlement.tx.witnesses.length, 3)
  assert.equal(arm.prefix.tx.witnesses[1].length, 2 + 181 * 2)
  assert.equal(arm.prefix.tx.witnesses[1], arm.settlement.tx.witnesses[1])
  assert.equal(arm.rejected.length, 11)
  for (const step of ['mint', 'rotate', 'burn', 'payment', 'settlement']) {
    assert.equal(arm[step].status.status, 'committed')
    txs.add(arm[step].tx_hash)
  }
  const signerRows = coverage.slice(10 * index, 10 * index + 10)
  assert.deepEqual(signerRows.map(row => row.step),
    ['mint','mint','rotate','rotate','burn','payment','payment','prefix','retained','suffix'])
  for (const row of signerRows) {
    const segment = row.profile.kind === 'resolved-segment'
    const domain = segment ? 'ckb-tcob-otxhash' : row.step === 'payment' ? 'ckb-tcob-sgohash' : 'ckb-tcob-sighash'
    assert.equal(Buffer.from(row.profile.personalization).toString(), domain)
    if (!segment) {
      assert.equal(row.profile.kind, 'resolved-inputs')
      assert.equal(row.transaction, arm[row.step].tx_hash)
      continue
    }
    const result = {prefix: after.first.prior, retained: after.first.extended, suffix: after.second}[row.step]
    if (row.step !== 'prefix') assert.equal(row.transaction, arm.settlement.tx_hash)
    assert.equal(row.digest, '0x' + Buffer.from(result.digest).toString('hex'))
    assert.equal(row.packed, result.packed_hash)
    assert.equal(row.descriptor, result.descriptor)
    assert.deepEqual(row.group, result.coverage.group_inputs)
    assert.deepEqual(row.profile, result.coverage.profile)
    assert.equal(row.updates, result.coverage.updates.length)
  }
}
assert.equal(txs.size, 10)
console.log('Replayed three signing domains, ten committed spends, two prefix dry runs and 22 refusals.')
