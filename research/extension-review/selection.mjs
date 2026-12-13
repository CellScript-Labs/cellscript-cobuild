// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {join} from 'node:path'
import {pathToFileURL} from 'node:url'

const dir = process.argv[2]
const hex = bytes => '0x' + Buffer.from(bytes).toString('hex')
const data = Object.fromEntries(['extension','receipt','vector','signed','preflight'].map(name =>
  [name,JSON.parse(readFileSync(join(dir,name+'.json')))]))

async function verify(input) {
  const load = name => input[name]
  const plans = load('extension')
  const receipt = load('receipt')
  const rotation = receipt.rotate
  const final = Buffer.from(load('vector')[3].packed, 'hex')
  const witnesses = final.readUInt32LE(8)
  const first = witnesses + final.readUInt32LE(witnesses + 4) + 4
  const second = witnesses + final.readUInt32LE(witnesses + 8) + 4
  assert.equal(final.readUInt32LE(4), 12)
  assert.equal(first, witnesses + 16)
  assert.equal(rotation.tx.inputs.length, 1)
  assert.equal(rotation.status.status, 'committed')
  assert.deepEqual([hex(final.subarray(first, second-4)), hex(final.subarray(second))], rotation.tx.witnesses)
  assert.equal(final.readUInt32LE(first+16), 65)
  assert.equal(final.readUInt32LE(second+16), final.length - second - 20)
  const widths = [108,96,108,96]
  const pieces = []
  let cursor = second + 20
  for (const width of widths) {
    const size = width === 96 ? 96 : final.readUInt32LE(cursor) + 4
    assert(size <= width && size >= (width === 96 ? 96 : 45))
    pieces.push(final.subarray(cursor, cursor + size))
    cursor += size
  }
  assert.equal(cursor, final.length)
  const wallet = final.subarray(first+20, first+85)

  // Reconstruct each unsigned or partially signed transaction from the
  // committed one. Only the first Lock and dedicated CPC witness can change.
  function candidate(count, reservations) {
    const lock = Buffer.concat(reservations.map((width,i) => i < count ? pieces[i] : Buffer.alloc(width)))
    const packed = Buffer.concat([final.subarray(0, second+20), lock])
    packed.fill(0, first+20, first+85)
    packed.writeUInt32LE(packed.length, 0)
    packed.writeUInt32LE(packed.length-witnesses, witnesses)
    const size = lock.length + 20
    for (const pos of [-4,0,8,12]) packed.writeUInt32LE(size, second+pos)
    packed.writeUInt32LE(lock.length, second+16)
    return packed
  }

  assert.equal(plans.length, 2)
  const [a,b] = plans
  assert.equal(a.mode, 'compiled-source')
  assert.equal(b.mode, 'independent')
  assert.deepEqual({...a, mode:b.mode}, b)
  for (const plan of plans) {
    const sdk = plan.mode === 'compiled-source' ? 'developer-sdk' : 'architect-sdk'
    const {reviewSigningMessage} = await import(pathToFileURL(join(dir,'bundle',sdk,'src/index.ts')))
    const hash = bytes => hex(reviewSigningMessage(bytes, {
      mode:{kind:'blake2b256', personalization:[...Buffer.from('ckb-default-hash')]},
      prefix:[], suffix:[], parts:[{frame:'raw',span:{offset:0,length:bytes.length}}]
    }).message.digest)
    const session = rotation.sessions.find(s=>s.mode===plan.mode)
    assert.equal(session.digest, plan.digest)
    assert.deepEqual(session.members.map(m=>m.algorithm), [0,7,0,7])
    assert.deepEqual(plan.writers.map(w=>w.status), ['eligible','eligible','eligible','seal-changed','unsigned'])
    let offset = 0
    for (const [i,w] of plan.writers.entries()) {
      assert.equal(w.writer, i)
      assert.deepEqual(w.predecessors, i===4 ? [0,1,2,3] : [])
      if (i===4) {
        assert.deepEqual(w.owner, receipt.owners[0])
        assert.deepEqual(w.seal, {slot:0,offset:0,placeholder:65,minimum:65,maximum:65})
        continue
      }
      const width = widths[i]
      assert.equal(hex(w.owner), session.members[i].key)
      assert.equal(hex(w.verifier), session.members[i].verifier)
      assert.deepEqual(w.seal, {slot:1,offset,placeholder:width,minimum:width===96?96:45,maximum:width})
      offset += width
    }
    const step = r => r.mode===plan.mode && r.step==='rotate'
    const records = load('preflight').filter(step)
    const rows = lane => records.filter(r=>r.lane===lane)
    const previous = [108,96,108,1]
    for (const [lane, reservations, order] of [
      ['compact',[1,1,1,1],[0,1,2,3,4]],
      ['full',widths,[0,1,2,3,4]],
      ['partial',previous,[0,1,2,3]],
      ['extended',widths,[3,4]]
    ]) {
      assert.deepEqual(rows(lane).map(r=>r.writer), order)
      for (const r of rows(lane)) {
        assert.equal(r.candidate, hash(candidate(r.writer,reservations)))
        assert.equal(r.request_digest, r.writer===4 ? session.wallet : session.digest)
      }
    }
    assert.equal(plan.unsigned, hash(candidate(0,widths)))
    assert.equal(plan.proposed, hash(candidate(3,widths)))
    assert.equal(plan.prior, hash(candidate(4,previous)))
    assert.equal(plan.final, hash(final))
    assert.deepEqual(plan.signed_seals, [...pieces,wallet].map(hash))
    // The deterministic test signer reproduces the fourth proof after a
    // fresh request. A matching proof alone cannot authorize the new slot.
    assert.deepEqual(plan.prior_seals, pieces.map(hash))
    const signed = load('signed').filter(r=>step(r) && r.lane==='extended')
    assert.equal(signed.length, 1)
    assert.equal(signed[0].execution.transaction, plan.final)
    assert.notEqual(hash(candidate(3,previous)), plan.proposed)
    assert.notEqual(hash(candidate(4,widths)), plan.final)
  }
}

await verify(data)
console.log('Both SDKs reconstructed all 32 rotation requests, three retained proofs, a fresh fourth request and the final wallet')

// Change both reports together to test the independent reconstruction
// even when the two modes still agree.
const mutations = [
  p => { p.writers[3].status = 'eligible' },
  p => { p.writers[4].predecessors.pop() },
  p => { p.writers[2].seal.offset++ },
  p => { p.writers[1].owner[0] ^= 1 },
  p => { p.writers[0].verifier[0] ^= 1 },
  p => { p.proposed = p.prior },
  p => { p.prior_seals[1] = p.prior_seals[0] },
  p => { p.signed_seals[4] = p.signed_seals[3] },
]
for (const change of mutations) {
  const altered = structuredClone(data.extension)
  altered.forEach(change)
  await assert.rejects(verify({...data, extension:altered}), {code:'ERR_ASSERTION'})
}
const omitted = data.preflight.filter(r => !(r.lane==='extended' && r.writer===3 && r.step==='rotate'))
assert.equal(omitted.length, data.preflight.length-2)
await assert.rejects(verify({...data,preflight:omitted}), {code:'ERR_ASSERTION'})
console.log('Rejected eight jointly altered reviews and a missing dispatch in both modes')
