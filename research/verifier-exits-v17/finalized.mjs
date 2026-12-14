// SPDX-License-Identifier: MIT
// Compare the Rust application receipt with CKB bytes and VM observations.
// Session and request commitments stay local to the particular preparation.
import assert from 'node:assert/strict'
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'

const [dir, id, execution] = process.argv.slice(2)
assert.ok(['a', 'b'].includes(id))
assert.ok(['', '--fresh'].includes(execution))
const read = key => JSON.parse(readFileSync(join(dir, key + '.json')))
const records = read('private-finalized')
const signed = read('signed')
const run = read('receipt')
const fresh = execution === '--fresh'
const nodes = fresh ? read('node') : JSON.parse(readFileSync(join(process.env.CPC_ARCHIVE, id + '-node.json')))
const hex = bytes => '0x' + Buffer.from(bytes).toString('hex')
const same = (a, b) => a.mode === b.mode && a.step === b.step && a.lane === b.lane

// Decode the two WitnessArgs in the CPC fixture from the table and vector
// headers. Do not use any offsets supplied by the adapter to find the seals.
function unpack (tx) {
  const word = i => tx.readUInt32LE(i)
  assert.equal(word(0), tx.length)
  assert.equal(word(4), 12)
  const vector = word(8)
  assert.equal(word(vector), tx.length - vector)
  assert.equal(word(vector + 4), 12)
  const starts = [vector + 12, vector + word(vector + 8), tx.length]
  const locks = [0, 1].map(slot => {
    const table = starts[slot] + 4
    const end = starts[slot + 1]
    assert.equal(word(table - 4), end - table)
    assert.equal(word(table), end - table)
    assert.equal(word(table + 4), 16)
    const input = table + word(table + 8)
    const output = table + word(table + 12)
    const offset = table + 20
    assert.ok(offset <= input && input <= output && output <= end)
    assert.equal(word(table + 16), input - offset)
    return { offset, bytes: tx.subarray(offset, input), input: tx.subarray(input, output), output: tx.subarray(output, end) }
  })
  return { raw: tx.subarray(12, vector), locks }
}

assert.equal(records.length, 22)
assert.equal(signed.length, records.length)
const layouts = []
for (const item of records) {
  const { mode, step, lane } = item
  const sdk = { 'compiled-source': 'developer-sdk', independent: 'architect-sdk' }[mode]
  const { reviewSigningMessage } = await import(pathToFileURL(join(dir, 'bundle', sdk, 'src/index.ts')))
  const hash = bytes => hex(reviewSigningMessage(bytes, {
    mode: { kind: 'blake2b256', personalization: [...Buffer.from('ckb-default-hash')] },
    prefix: [], suffix: [], parts: [{ frame: 'raw', span: { offset: 0, length: bytes.length } }]
  }).message.digest)
  const domain = (name, text) => hash(Buffer.concat([Buffer.from(name), Buffer.from([0]), Buffer.from(text)])).slice(2)
  const [observed] = signed.filter(row => same(item, row))
  assert.ok(observed && !layouts.some(row => same(item, row)))
  const { execution } = observed
  assert.equal(execution.exit, 0)
  const session = run[step].sessions.find(s => s.mode === mode)
  const r = JSON.parse(item.receipt)
  const checkpoint = JSON.parse(item.checkpoint)
  assert.equal(r.schema, 'cellscript-signing-receipt-v1')
  assert.equal(r.state, 'application-verified')
  assert.equal(r.artifact_assurance, mode)
  assert.equal(r.selection, null)
  assert.equal(r.session, checkpoint.session)
  assert.equal(domain(r.schema, item.receipt), item.commitment)
  if (mode === 'independent' && lane === 'full') {
    const [{ restored }] = nodes.filter(row => row.step === step)
    const identity = JSON.parse(restored.identity)
    assert.equal(identity.schema, 'cellscript-recovery-journal-identity-v2')
    assert.equal(domain(identity.schema, restored.identity), restored.commitment)
    assert.equal(identity.signing.kind, 'signing-session')
    // Receipt identities include the original build location. The offline
    // preparation can differ even though both packed transactions agree.
    if (fresh) assert.equal(identity.signing.receipt, item.commitment)
    for (const field of ['raw_transaction_hash', 'unsigned_serialized_transaction_hash', 'signed_serialized_transaction_hash']) {
      assert.equal(identity[field], r[field])
    }
  }
  assert.equal(checkpoint.profile, 'cellscript-signing-checkpoint-v1')
  assert.equal(domain(checkpoint.profile, item.checkpoint), item.checkpoint_commitment)
  const packed = Buffer.from(item.packed, 'hex')
  const unsigned = Buffer.from(item.unsigned, 'hex')
  const before = unpack(unsigned)
  const after = unpack(packed)
  assert.deepEqual(after.raw, before.raw)
  assert.equal(hash(after.raw), r.raw_transaction_hash)
  assert.equal(r.raw_transaction_hash, run[step].tx_hash)
  assert.equal(r.network_chain_id, 'ckb_integration_test')
  assert.equal(r.network_genesis_hash, run.genesis)
  assert.equal(hash(unsigned), r.unsigned_serialized_transaction_hash)
  assert.equal(hash(packed), r.signed_serialized_transaction_hash)
  assert.equal(packed.length, r.signed_serialized_transaction_size_bytes)
  assert.equal(checkpoint.candidate, execution.transaction)
  assert.equal(hash(packed), execution.transaction)
  const n = execution.children.length
  assert.equal(session.members.length, n)
  assert.equal(r.approvals.length, n + 1)
  assert.equal(checkpoint.approvals.length, n + 1)
  assert.equal(item.requests.length, n + 1)
  const source = [0, 0]
  const target = [0, 0]
  const ranges = []
  for (const [writer, row] of r.approvals.entries()) {
    const wallet = writer === n
    const slot = wallet ? 0 : 1
    const i = checkpoint.approvals.findIndex(a => a.writer === writer)
    assert.ok(i >= 0)
    const saved = checkpoint.approvals[i]
    const request = JSON.parse(item.requests[i])
    assert.equal(row.writer, writer)
    assert.equal(row.request, saved.request)
    assert.equal(request.writer, writer)
    assert.equal(request.session, r.session)
    assert.equal(row.request, domain('cellscript-checkpoint-request-v1', item.requests[i]))
    assert.equal(row.descriptor, request.descriptor)
    assert.deepEqual(row.predecessors, request.predecessors)
    assert.deepEqual(row.predecessors, wallet ? ranges.map((p, j) => [j, p.seal_hash]) : [])
    const reservation = row.reservation
    assert.deepEqual(reservation.field, { kind: 'lock' })
    assert.equal(reservation.slot, slot)
    assert.equal(reservation.offset, source[slot])
    assert.equal(row.payload_offset, target[slot])
    const lock = after.locks[slot]
    const start = lock.offset + target[slot]
    assert.equal(row.packed_offset, start)
    let length = 65
    if (!wallet) {
      const child = execution.children[writer]
      const member = session.members[writer]
      assert.equal(hex(row.owner), member.key)
      assert.equal(hex(row.verifier), member.verifier)
      assert.equal(child.algorithm, member.algorithm)
      const frame = child.algorithm === 0 ? 4 : 0
      const size = frame ? packed.readUInt32LE(start) : 96
      assert.equal(size, child.proof_bytes)
      length = size + frame
      assert.equal(hash(packed.subarray(start + frame, start + length)), child.proof_hash)
    }
    assert.equal(row.length, length)
    assert.ok(length >= reservation.minimum && length <= reservation.maximum)
    const seal = packed.subarray(start, start + length)
    assert.equal(seal.toString('hex'), saved.seal)
    assert.equal(hash(seal), row.seal_hash)
    ranges.push({ writer, slot, start, length, seal_hash: row.seal_hash })
    source[slot] += reservation.placeholder
    target[slot] += length
  }
  for (const slot of [0, 1]) {
    const prior = before.locks[slot]
    const current = after.locks[slot]
    assert.deepEqual(prior.bytes, Buffer.alloc(source[slot]))
    assert.equal(current.bytes.length, target[slot])
    for (const field of ['input', 'output']) assert.deepEqual(current[field], prior[field])
  }
  layouts.push({ mode, step, lane, transaction: execution.transaction, ranges })
}
for (const row of layouts) {
  const peers = layouts.filter(p => p.step === row.step)
  assert.equal(peers.length, row.step === 'rotate' ? 6 : 4)
  for (const other of peers) {
    assert.equal(other.transaction, row.transaction)
    assert.deepEqual(other.ranges, row.ranges)
  }
}
writeFileSync(join(dir, 'layouts.json'), JSON.stringify(layouts, null, 2) + '\n')
