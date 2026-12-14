// SPDX-License-Identifier: MIT
// Compare the Rust application receipt with CKB bytes and VM observations.
// Session and request commitments stay local to the particular preparation.
import assert from 'node:assert/strict'
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'
import { reviewStatuses } from './status.mjs'

const [dir, id, execution] = process.argv.slice(2)
assert.ok(['a', 'b'].includes(id))
assert.ok(['', '--fresh'].includes(execution))
const read = key => JSON.parse(readFileSync(join(dir, key + '.json')))
const records = read('private-finalized')
const walletProgress = read('private-wallet-progress')
const policyRuns = read('preflight').filter(row => !row.wallet)
const consumed = new Set()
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
    return { table, witness: tx.subarray(table, end), offset, bytes: tx.subarray(offset, input),
      input: tx.subarray(input, output), output: tx.subarray(output, end) }
  })
  return { raw: tx.subarray(12, vector), locks }
}

function word (n) {
  const bytes = Buffer.alloc(4)
  bytes.writeUInt32LE(n)
  return bytes
}

function table (fields) {
  let offset = 4 + 4 * fields.length
  const starts = fields.map(bytes => {
    const start = word(offset)
    offset += bytes.length
    return start
  })
  return Buffer.concat([word(offset), ...starts, ...fields])
}

// This fixture has exactly two WitnessArgs. Rebuild the lock payloads in
// writer order even when an earlier approval arrived after a later one.
function candidate (before, approvals, accepted) {
  const witnesses = before.locks.map(({ input, output }, slot) => {
    const payload = Buffer.concat(approvals.filter(row => row.reservation.slot === slot)
      .map(row => accepted.get(row.writer) ?? Buffer.alloc(row.reservation.placeholder)))
    const args = table([Buffer.concat([word(payload.length), payload]), input, output])
    return Buffer.concat([word(args.length), args])
  })
  return table([before.raw, table(witnesses)])
}

function expectedState (before, approvals, accepted, hash) {
  const wallet = approvals.length - 1
  const original = unpack(candidate(before, approvals, new Map()))
  const packed = candidate(before, approvals, accepted)
  const current = unpack(packed)
  const initial = [0, 0]
  const cursor = [0, 0]
  const placements = approvals.map(({ writer, reservation }, index) => {
    assert.equal(writer, index)
    const { slot, placeholder } = reservation
    assert.equal(slot, writer === wallet ? 0 : 1)
    assert.equal(reservation.offset, initial[slot])
    const unsigned = original.locks[slot].offset + initial[slot]
    const start = cursor[slot]
    const offset = current.locks[slot].offset + start
    const seal = accepted.get(writer)
    const bytes = seal ?? Buffer.alloc(placeholder)
    assert.deepEqual(packed.subarray(offset, offset + bytes.length), bytes)
    initial[slot] += placeholder
    cursor[slot] += bytes.length
    return {
      writer, reservation, unsigned_packed_offset: unsigned, payload_offset: start,
      packed_offset: offset, length: bytes.length, seal_hash: seal ? hash(seal) : null
    }
  })
  assert.deepEqual(cursor, current.locks.map(lock => lock.bytes.length))
  const progress = {
    candidate: hash(packed),
    stage: accepted.size === 0 ? 'unsigned'
      : accepted.size === approvals.length ? 'awaiting-final-verification' : 'partially-authorized',
    writers: approvals.map((_, i) => accepted.has(i) ? 'accepted'
      : i === wallet && accepted.size < wallet ? 'waiting' : 'ready')
  }
  return { progress, placements }
}

// Compute probe ranges from the deployed algorithms and approved frames.
// The active candidate still contains original reservations for missing writers.
function checkApproval (before, approvals, accepted, children, hash, preview, transaction) {
  const writer = children.findIndex((_, i) => !accepted.has(i))
  assert.ok(writer >= 0)
  const filled = new Map(accepted)
  let cursor = 0
  const ranges = children.map(({ algorithm }, index) => {
    assert.ok([0, 7].includes(algorithm))
    const framed = algorithm === 0
    const maximum = framed ? 108 : 96
    const minimum = framed ? 45 : 96
    if (!filled.has(index)) {
      filled.set(index, framed ? Buffer.concat([word(104), Buffer.alloc(104)]) : Buffer.alloc(96))
    }
    const offset = cursor
    const length = filled.get(index).length
    cursor += length
    return { writer: index, offset, length, minimum, maximum }
  })
  const probe = candidate(before, approvals, filled)
  assert.equal(transaction, hash(probe))
  assert.deepEqual(Buffer.from(read('private-status-' + transaction).packed, 'hex'), probe)
  assert.deepEqual(preview, { writer, candidate: hash(candidate(before, approvals, accepted)), probe: transaction, ranges })
}

// Dispatch follows the forward signing order, even if the checkpoint
// used to finalize the transaction was restored in a different order.
function reviewWallet (item, receipt, checkpoint, before, children, hash) {
  const n = receipt.approvals.length - 1
  const policies = Array.from({ length: n }, (_, i) => i)
  const lanes = [item.lane]
  if (item.step === 'rotate' && item.lane === 'full') lanes.push('partial')
  return lanes.flatMap(lane => {
    const rows = walletProgress.filter(row => same(row, { ...item, lane }))
    const partial = lane === 'partial'
    const expected = partial ? [...policies, null] : [...(lane === 'extended' ? [3] : policies), n, null]
    assert.deepEqual(rows.map(row => row.writer), expected)
    const approvals = structuredClone(receipt.approvals)
    if (partial) {
      // The initial rotation has only a one-byte placeholder for the last
      // policy seal. This fixture reissues the same deterministic Schnorr
      // proof under a different request after the reservation changes.
      assert.deepEqual(approvals.map(a => a.reservation.placeholder), [108, 96, 108, 96, 65])
      approvals[3].reservation.placeholder = 1
    }
    return rows.map(row => {
      assert.ok(!consumed.has(row))
      consumed.add(row)
      assert.equal(row.resize, partial && row.writer === null)
      assert.deepEqual(row.steps, item.schedule.steps)
      const count = row.writer ?? (partial ? n : n + 1)
      const accepted = new Map(checkpoint.approvals
        .filter(a => a.writer < count).map(a => [a.writer, Buffer.from(a.seal, 'hex')]))
      assert.equal(accepted.size, count)
      const state = expectedState(before, approvals, accepted, hash)
      assert.deepEqual(row.progress, state.progress)
      assert.deepEqual(row.placements, state.placements)
      if (count < n) {
        const runs = policyRuns.filter(run => same(run, row) && run.writer === row.writer)
        assert.equal(runs.length, 1)
        assert.equal(runs[0].candidate, state.progress.candidate)
        checkApproval(before, approvals, accepted, children, hash, row.approval, runs[0].probe)
      } else {
        assert.equal(row.approval, null)
      }
      if (row.resize) assert.equal(row.delayed, null)
      else if (row.writer !== null) assert.deepEqual(row.delayed, [])
      const ranges = row.placements.map(p => [p.unsigned_packed_offset, p.packed_offset, p.length])
      return { lane, writer: row.writer, resize: row.resize, candidate: row.progress.candidate, ranges }
    })
  })
}

function reviewSchedule (item, receipt, checkpoint, before, children, hash, domain) {
  const { schedule, progress, placements } = item
  const n = children.length
  assert.equal(schedule.profile, 'cellscript-signing-session-v9')
  assert.equal(schedule.writers.length, n + 1)
  assert.equal(schedule.steps.length, n + 1)
  assert.equal(progress.length, n + 1)
  assert.equal(placements.length, progress.length)
  const policies = children.map((_, i) => i)
  const widths = children.map(({ algorithm }) => {
    assert.ok([0, 7].includes(algorithm))
    return algorithm === 0 ? [45, 108] : [96, 96]
  })
  const head = before.locks[0]
  const extra = before.locks[1]
  const base = 32 + 8 + (20 + 65 + head.input.length + head.output.length) + 8 +
    (20 + extra.input.length + extra.output.length)
  const walletBytes = i => widths.reduce((size, range) => size + range[i], base)
  const policyBytes = 32 + before.raw.length
  for (const [i, row] of receipt.approvals.entries()) {
    const writer = schedule.writers[i]
    for (const field of ['owner', 'verifier', 'executable']) assert.deepEqual(writer[field], row[field])
    assert.deepEqual(writer.seal, row.reservation)
    const wallet = i === n
    assert.deepEqual([writer.seal.minimum, writer.seal.maximum], wallet ? [65, 65] : widths[i])
    assert.equal(writer.transcript.kind, wallet ? 'lock' : 'packed')
    assert.deepEqual(schedule.steps[i], {
      predecessors: wallet ? policies : [],
      wave: wallet ? 1 : 0,
      input_bytes: wallet ? { minimum: walletBytes(0), maximum: walletBytes(1) }
        : { minimum: policyBytes, maximum: policyBytes }
    })
  }
  const accepted = new Map()
  const check = (state, positions) => {
    const expected = expectedState(before, receipt.approvals, accepted, hash)
    assert.deepEqual(state, { session: receipt.session, ...expected.progress })
    assert.deepEqual(positions, expected.placements)
  }
  check(schedule.progress, schedule.placements)
  // Reconstruct the empty and policy-only checkpoints without relying on
  // the delivery order of the sequential signing run.
  const { parallel } = item
  const initial = JSON.parse(parallel.initial)
  assert.deepEqual(initial, {
    profile: checkpoint.profile, session: receipt.session,
    candidate: schedule.progress.candidate, approvals: []
  })
  const controls = ['wallet-before-policy', 'stale-request']
  if (n > 1) controls.push('duplicate-owner')
  controls.push('invalid-final-proof')
  assert.deepEqual(parallel.refused.map(row => row.control), controls)
  for (const row of parallel.refused) {
    assert.equal(row.checkpoint, domain(initial.profile, parallel.initial))
    check(row.progress, row.placements)
  }
  const partial = JSON.parse(parallel.checkpoint)
  assert.equal(parallel.commitment, domain(checkpoint.profile, parallel.checkpoint))
  const order = [...policies].reverse()
  const reversed = order.map(writer => checkpoint.approvals.find(a => a.writer === writer))
  const finished = walletProgress.filter(row => same(row, item) && row.writer === null && !row.resize)
  assert.equal(finished.length, 1)
  assert.equal(finished[0].delayed.length, n - 1)
  assert.equal(parallel.delayed.length, n - 1)
  const delayed = parallel.delayed.map((row, writer) => {
    assert.equal(row.writer, writer)
    const approvals = reversed.filter(a => a.writer !== writer)
    for (const a of approvals) accepted.set(a.writer, Buffer.from(a.seal, 'hex'))
    check(row.progress, row.placements)
    assert.equal(row.commitment, domain(checkpoint.profile, row.checkpoint))
    assert.deepEqual(JSON.parse(row.checkpoint), { ...initial, approvals, candidate: row.progress.candidate })
    const { transaction, children: calls, exit } = row.observed
    assert.equal(exit, 48)
    assert.equal(calls.length, writer + 1)
    assert.deepEqual(calls.slice(0, writer), children.slice(0, writer))
    const framed = children[writer].algorithm === 0
    const zero = Buffer.alloc(framed ? 104 : 96)
    assert.deepEqual(calls[writer], {
      ...children[writer], status: 1, proof_bytes: zero.length, proof_hash: hash(zero)
    })
    checkApproval(before, receipt.approvals, accepted, children, hash, finished[0].delayed[writer], transaction)
    accepted.clear()
    return { writer, transaction, exit, waits: calls.map(child => child.status) }
  })
  for (const { writer, seal } of reversed) accepted.set(writer, Buffer.from(seal, 'hex'))
  check(parallel.partial, parallel.partial_placements)
  assert.deepEqual(partial, { ...initial, approvals: reversed, candidate: parallel.partial.candidate })
  assert.deepEqual(parallel.partial, progress[n - 1])
  const wallet = checkpoint.approvals.at(-1)
  assert.equal(wallet.writer, n)
  assert.equal(parallel.wallet_request, wallet.request)
  accepted.set(n, Buffer.from(wallet.seal, 'hex'))
  check(parallel.complete, parallel.complete_placements)
  assert.deepEqual(parallel.complete, progress[n])
  accepted.clear()
  for (const [i, { writer, seal }] of checkpoint.approvals.entries()) {
    const prior = i === 0 ? schedule.progress : progress[i - 1]
    assert.equal(prior.writers[writer], 'ready')
    accepted.set(writer, Buffer.from(seal, 'hex'))
    check(progress[i], placements[i])
  }
  for (const [writer, position] of placements[n].entries()) {
    for (const key of ['writer', 'reservation', 'payload_offset', 'packed_offset', 'length', 'seal_hash']) {
      assert.deepEqual(position[key], receipt.approvals[writer][key])
    }
  }
  return { order, controls, delayed, before_wallet: partial.candidate }
}

assert.equal(records.length, 22)
assert.equal(walletProgress.length, 100)
assert.equal(policyRuns.length, 54)
assert.equal(walletProgress.filter(row => row.approval !== null).length, policyRuns.length)
assert.equal(signed.length, records.length)
const delayed = records.flatMap(({ step, mode, parallel }) =>
  parallel.delayed.map(({ writer, observed }) => ({ ...observed, step, mode, writer })))
await reviewStatuses(dir, run, read('events'), delayed, unpack, hex)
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
  const parallel = reviewSchedule(item, r, checkpoint, before, execution.children, hash, domain)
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
    const bounds = item.schedule.steps[writer].input_bytes
    assert.equal(request.transcript.kind, wallet ? 'lock' : 'packed')
    const transcript = request.transcript.value
    if (wallet) {
      assert.equal(transcript.profile.kind, 'secp-sighash')
      const actual = after.locks.map(lock => 20 + lock.bytes.length + lock.input.length + lock.output.length)
      assert.deepEqual(transcript.updates.map(u => [u.source.kind, u.frame, u.bytes]), [
        ['transaction-hash', 'none', 32], ['group-head', 'u64-le', actual[0]], ['extra', 'u64-le', actual[1]]
      ])
      const size = 32 + 8 + actual[0] + 8 + actual[1]
      assert.ok(bounds.minimum <= size && size <= bounds.maximum)
    } else {
      assert.deepEqual(transcript.parts, [{ frame: 'raw', span: { offset: 12, length: before.raw.length } }])
      assert.deepEqual(transcript.prefix, item.schedule.writers[writer].policy)
      assert.deepEqual(transcript.suffix, [])
      assert.deepEqual(transcript.mode, { kind: 'blake2b256', personalization: [...Buffer.from('cs-cpc-auth-v1')] })
      assert.equal(transcript.prefix.length + before.raw.length, bounds.minimum)
      const reviewed = reviewSigningMessage(packed, transcript)
      assert.equal(hex(reviewed.message.digest), hex(request.message.digest))
    }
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
  const wallet = reviewWallet(item, r, checkpoint, before, execution.children, hash)
  layouts.push({ mode, step, lane, transaction: execution.transaction, ranges, parallel, wallet })
}
assert.equal(consumed.size, walletProgress.length)
for (const row of layouts) {
  const peers = layouts.filter(p => p.step === row.step)
  assert.equal(peers.length, row.step === 'rotate' ? 6 : 4)
  for (const other of peers) {
    assert.equal(other.transaction, row.transaction)
    assert.deepEqual(other.ranges, row.ranges)
    assert.deepEqual(other.parallel, row.parallel)
    if (other.lane === row.lane) assert.deepEqual(other.wallet, row.wallet)
  }
}
writeFileSync(join(dir, 'layouts.json'), JSON.stringify(layouts, null, 2) + '\n')
