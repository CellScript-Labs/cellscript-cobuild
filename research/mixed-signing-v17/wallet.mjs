// SPDX-License-Identifier: MIT
// Run before each signing step. For recorded transactions reconstruct both
// intermediate candidates from the independently replayed final bytes.
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {resolve as path} from 'node:path'
import {pack, resolve, bytes} from './wire.mjs'
import * as dev from '../../target/mixed-review/developer-sdk/src/index.ts'
import * as arch from '../../target/mixed-review/architect-sdk/src/index.ts'

const json = name => JSON.parse(readFileSync(name))
const saved = name => json(path(process.env.RUN_DIR, name + '.json'))
const hex = data => '0x' + data.toString('hex')
const modes = [['developer', dev, 'compiled-source'], ['architect', arch, 'independent']]

function checkMessages(mixed, tx, phase) {
  const packed = pack(tx)
  const cells = resolve(tx, [mixed.issued])
  const standard = bytes(tx.witnesses[0])
  const raw = bytes(tx.witnesses[1])
  const extra = bytes(tx.witnesses[2])
  assert.equal(tx.witnesses.length, 3)
  assert.equal(standard.length, 133)
  assert.equal(standard.subarray(20, 85).equals(Buffer.alloc(65)), phase !== 'final')
  assert.equal(raw.length, 81)
  assert.equal(raw.subarray(16).equals(Buffer.alloc(65)), phase === 'preview')
  assert.equal(extra.length, 44)
  assert.deepEqual(standard.subarray(89), extra)
  const reports = []
  for (const [mode, sdk] of modes) {
    const native = sdk.encodeEntryWitness('action', 'verify', [hex(extra.subarray(8, 40)), 2])
    assert.deepEqual(extra, Buffer.from(native))
    const report = phase === 'final'
      ? {messages: saved('burn-coverage').map(entry => entry.trace)}
      : saved(mode + '-' + phase)
    assert.equal(report.messages.length, 2)
    if (phase === 'request') {
      assert.equal(report.request.descriptor, report.messages[0].descriptor)
      assert.deepEqual(report.request.message.digest, report.messages[0].digest)
    }
    if (phase !== 'preview') {
      const before = saved(mode + '-preview').messages
      for (const [i, after] of report.messages.entries()) {
        assert.notEqual(after.packed_hash, before[i].packed_hash)
        assert.deepEqual({...after, packed_hash: before[i].packed_hash}, before[i])
      }
    }
    for (const [i, trace] of report.messages.entries()) {
      const {lock_hash, profile} = trace.coverage
      assert.deepEqual(trace.coverage.group_inputs, [i])
      const review = (body, inputs = cells) =>
        sdk.reviewResolvedLockMessage(body, inputs, Buffer.from(lock_hash, 'hex'), profile)
      assert.deepEqual(review(packed), trace)
      assert.throws(() => review(packed, [...cells].reverse()))
      const alter = index => {
        const changed = structuredClone(tx)
        const field = bytes(changed.witnesses[index])
        field[field.length - 1] ^= 1
        changed.witnesses[index] = hex(field)
        return review(pack(changed))
      }
      assert.notDeepEqual(alter(2).digest, trace.digest)
      assert.deepEqual(alter(1).digest, trace.digest)
      if (i === 0) assert.notDeepEqual(alter(0).digest, trace.digest)
      else assert.deepEqual(alter(0).digest, trace.digest)
    }
    reports.push(report)
  }
  if (phase === 'request') assert.notEqual(reports[0].commitment, reports[1].commitment)
  assert.deepEqual(reports[0].messages, reports[1].messages)
  console.log('Both generated SDKs reproduced both Lock messages at ' + phase)
}

function replay() {
  const {mixed, genesis} = saved('mixed')
  const {steps, rejections, signing_digests} = saved('mixed-groups')
  const {redeemed, issued} = mixed
  assert.equal(rejections, 6)
  assert.equal(issued.status.status, 'committed')
  assert.equal(redeemed.status.status, 'committed')
  assert.equal(steps[1].tx_hash, redeemed.tx_hash)
  assert.equal(steps[1].cycles, Number(redeemed.cycles))
  const final = redeemed.tx
  const pending = structuredClone(final)
  pending.witnesses[0] = hex(bytes(final.witnesses[0]).fill(0, 20, 85))
  const empty = structuredClone(pending)
  empty.witnesses[1] = hex(bytes(pending.witnesses[1]).fill(0, 16))
  checkMessages(mixed, empty, 'preview')
  checkMessages(mixed, pending, 'request')
  checkMessages(mixed, final, 'final')
  const packed = pack(final)
  const burn = saved('burn-coverage')
  const sessions = new Set()
  const checkpoints = new Set()
  for (const item of burn) {
    assert.equal('0x' + item.digest, signing_digests.burn[item.owner])
    assert.notEqual(signing_digests.burn[item.owner], signing_digests.reversed[item.owner])
  }
  for (const [mode, , assurance] of modes) {
    const {request, commitment, messages} = saved(mode + '-request')
    const {receipt, pool, checkpoint, packed: signed} = saved(mode + '-final')
    assert.equal(signed, packed.toString('hex'))
    assert.equal(receipt.session, request.session)
    assert.equal(receipt.artifact_assurance, assurance)
    assert.equal(receipt.network_genesis_hash, genesis)
    assert.equal(receipt.state, 'application-verified')
    assert.equal(receipt.approvals.length, 1)
    const [response] = receipt.approvals
    assert.equal(response.request, commitment)
    assert.equal(response.descriptor, request.descriptor)
    assert.equal(response.writer, 0)
    assert.equal(response.reservation.slot, 0)
    assert.equal(response.reservation.field.kind, 'lock')
    assert.equal(response.length, 65)
    assert.deepEqual(packed.subarray(response.packed_offset, response.packed_offset + 65),
                     bytes(final.witnesses[0]).subarray(20, 85))
    assert.equal(receipt.unsigned_serialized_transaction_hash, '0x' + messages[0].packed_hash)
    assert.equal(receipt.signed_serialized_transaction_hash, '0x' + burn[0].trace.packed_hash)
    assert.equal(receipt.signed_serialized_transaction_size_bytes, packed.length)
    assert.equal(receipt.raw_transaction_hash, redeemed.tx_hash)
    for (const key of ['raw_transaction_hash', 'signed_serialized_transaction_hash', 'bundle_hash'])
      assert.equal(pool[key], receipt[key])
    assert.equal(pool.tx_pool_accepted, true)
    assert.equal(pool.aggregate_dry_run_cycles, steps[1].cycles)
    assert.equal(pool.tx_pool_cycles, steps[1].cycles)
    assert.match(checkpoint, /^[0-9a-f]{64}$/)
    sessions.add(receipt.session)
    checkpoints.add(checkpoint)
  }
  assert.equal(sessions.size, 2)
  assert.equal(checkpoints.size, 2)
}

const phase = process.argv[2]
if (phase === 'replay') replay()
else {
  assert.ok(phase === 'preview' || phase === 'request')
  const {mixed} = json('target/pending.json')
  checkMessages(mixed, mixed.redeemed.tx, phase)
}
