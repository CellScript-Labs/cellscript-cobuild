// SPDX-License-Identifier: MIT
// Recheck the host verifier directly against the node's two Lock fields.
// Do not use the wallet's encoder or state to locate a response.
import assert from 'node:assert/strict'
import {spawnSync} from 'node:child_process'
import {readFileSync} from 'node:fs'
import {join} from 'node:path'

const trials = process.argv[2]
const counts = {der:0,bip340:0,wallet:0}
function lockField(raw) {
  const b = Buffer.from(raw.slice(2),'hex')
  assert.equal(b.readUInt32LE(),b.length)
  assert.equal(b.readUInt32LE(4),16)
  const end = b.readUInt32LE(8)
  assert.equal(b.readUInt32LE(16),end-20)
  return b.subarray(20,end)
}
function check(profile,identity,message,proof) {
  function run(owner,digest,seal) {
    const result = spawnSync(process.env.CPC_VERIFY,[profile,owner,digest,seal.toString('hex')])
    if (result.error) throw result.error
    return result.status
  }
  const other = hex => (hex.startsWith('0') ? '1' : '0') + hex.slice(1)
  const owner = identity.slice(2,42), digest = message.slice(2)
  assert.equal(run(owner,digest,proof),0)
  assert.equal(run(other(owner),digest,proof),1)
  assert.equal(run(owner,other(digest),proof),1)
  assert.equal(run(owner,digest,proof.subarray(1)),1)
  counts[profile]++
}
for (const id of ['a','b']) {
  const receipt = JSON.parse(readFileSync(join(trials,id+'.json')))
  for (const step of ['initialize','migrate','hybrid','rotate','exercise']) {
    const {tx,sessions} = receipt[step]
    const [wallet,policy] = tx.witnesses.map(lockField)
    const {members,digest,wallet:message} = sessions[0]
    let offset = 0
    for (const member of members) {
      const der = member.algorithm === 0
      assert.equal(member.algorithm,der ? 0 : 7)
      const size = der ? policy.readUInt32LE(offset) : 96
      if (der) offset += 4
      const proof = policy.subarray(offset,offset+size)
      assert.equal(proof.length,size)
      check(der ? 'der' : 'bip340',member.key,digest,proof)
      offset += size
    }
    assert.equal(offset,policy.length)
    check('wallet',tx.outputs[0].lock.args,message,wallet)
  }
}
assert.equal(counts.der+counts.bip340,22)
assert.equal(counts.wallet,10)
console.log('Checked 32 proofs and 96 identity, digest and length controls',counts)
