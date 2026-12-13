// SPDX-License-Identifier: MIT
import { strict as assert } from 'node:assert'
import { readFileSync } from 'node:fs'
import { createHash } from 'node:crypto'
import { join } from 'node:path'

const get = name => readFileSync(join(process.env.RUN_DIR,name),'utf8')
const report = JSON.parse(get('signed.json'))
const rows = get('dispatch.jsonl').trim().split('\n').map(JSON.parse)
const sha = process.argv[2] === '--fresh'
  ? createHash('sha256').update(readFileSync(process.env.CKB_BIN)).digest('hex')
  : '4920513cd602d55393c860a20502a1b20b472a8d5b81d06f63579933585c21bb'
assert.equal(report.binary_sha256,'0x'+sha)
assert.equal(report.revision,readFileSync('node/ckb.rev','utf8').trim())
assert.equal(report.deployment.status.status,'committed')
assert.equal(rows.length,4)
assert.notEqual(report.original.payment.tx_hash,report.cellscript.payment.tx_hash)
for (const [i,arm] of [report.original,report.cellscript].entries()) {
  const before = rows[2*i], after = rows[2*i+1]
  assert.equal(before.signed,false)
  assert.equal(after.signed,true)
  assert.equal(before.payment,arm.payment.tx_hash)
  assert.equal(after.payment,arm.payment.tx_hash)
  assert.equal(arm.rejected.length,11)
  for (const step of ['mint','rotate','burn','payment','settlement']) assert.equal(arm[step].status.status,'committed')
  assert.equal(arm.prefix.tx.witnesses[1],arm.settlement.tx.witnesses[1])
  assert.deepEqual(before.first.prior,after.first.prior)
  assert.deepEqual(before.first.prior.digest,before.first.extended.digest)
  assert.notEqual(before.first.prior.descriptor,before.first.extended.descriptor)
  for (const [original,signed] of [[before.first.extended,after.first.extended],[before.second,after.second]]) {
    assert.notEqual(original.packed_hash,signed.packed_hash)
    assert.deepEqual({...original,packed_hash:signed.packed_hash},signed)
  }
  console.log(i === 0 ? 'Original' : 'Translated',Number(arm.prefix.result.cycles),Number(arm.settlement.cycles))
}
