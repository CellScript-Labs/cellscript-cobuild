// SPDX-License-Identifier: MIT
// Derive the four verifier inputs from the candidate and the policy
// schedule. Keep the unredacted caller and loader bytes in RUN_DIR.
import assert from 'node:assert/strict'
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'

const signature = { module: 'cobuild::cryptographic_policy', declaration: 'PolicyError', variant: 'Signature', exit: 48 }

export async function reviewStatuses (dir, run, events, delayed, unpack, hex) {
  const program = readFileSync(process.env.AUTH_BIN)
  const rows = []
  const controls = new Set()
  assert.equal(events.length, 98)
  assert.equal(delayed.length, 30)
  for (const { transaction, step, mode, writer, children, verifier, exit } of [...events, ...delayed]) {
    const sdk = { 'compiled-source': 'developer-sdk', independent: 'architect-sdk' }[mode]
    const { boundedWitness, reviewStatusVerifier, reviewSigningMessage, failureCandidatesForExit } =
      await import(pathToFileURL(join(dir, 'bundle', sdk, 'src/index.ts')))
    assert.deepEqual(failureCandidatesForExit(48).protocol, signature)
    const digest = (bytes, domain = 'ckb-default-hash', prefix = []) => Buffer.from(reviewSigningMessage(bytes, {
      mode: { kind: 'blake2b256', personalization: [...Buffer.from(domain)] },
      prefix, suffix: [], parts: [{ frame: 'raw', span: { offset: 0, length: bytes.length } }]
    }).message.digest)
    const policy = run[step].sessions.find(row => row.mode === mode)
    assert.match(transaction, /^0x[0-9a-f]{64}$/)
    const log = JSON.parse(readFileSync(join(dir, 'private-status-' + transaction + '.json')))
    const packed = Buffer.from(log.packed, 'hex')
    assert.equal(hex(digest(packed)), transaction)
    const { raw, locks } = unpack(packed)
    const witnesses = locks.map(row => row.witness)
    const field = boundedWitness(witnesses, 1, { owner: 'lock', maximum: 2 * (4 + 104 + 96) })
    assert.equal(field.ok, true)
    assert.deepEqual({ slot: field.slot, offset: field.offset, length: field.bytes.length }, log.lock)
    assert.equal(locks[1].table + field.offset, locks[1].offset)
    assert.equal(field.offset + field.bytes.length, witnesses[1].length)
    assert.deepEqual(Buffer.from(field.bytes), locks[1].bytes)
    const message = digest(raw, 'cs-cpc-auth-v1', [...Buffer.from(policy.policy.slice(2), 'hex')])
    assert.equal(hex(message), policy.digest)
    assert.equal(log.reviews.length, children.length)
    assert.ok(children.length > 0 && children.length <= policy.members.length)
    const calls = []
    let cursor = 0
    const lock = Buffer.from(field.bytes)
    for (const [index, child] of children.entries()) {
      const { algorithm, key, verifier: image } = policy.members[index]
      assert.ok(algorithm === 0 || algorithm === 7)
      assert.equal(child.algorithm, algorithm)
      assert.equal(child.digest, policy.digest)
      assert.equal(child.key + '00'.repeat(12), key)
      assert.equal(image, verifier)
      const length = algorithm === 0 ? lock.readUInt32LE(cursor) : 96
      if (algorithm === 0) {
        assert.ok(length >= 41 && length <= 104)
        cursor += 4
      }
      assert.equal(length, child.proof_bytes)
      assert.ok(cursor + length <= lock.length)
      const proof = lock.subarray(cursor, cursor + length)
      assert.equal(hex(digest(proof)), child.proof_hash)
      const parts = [Uint8Array.of(algorithm), proof, message, Buffer.from(key.slice(2, 42), 'hex')]
      const observed = log.reviews[index]
      assert.equal(observed.witness_offset, field.offset + cursor)
      assert.equal(locks[1].table + observed.witness_offset, locks[1].offset + cursor)
      assert.equal(observed.pid, child.id)
      assert.equal(observed.wait, child.status)
      const event = { kind: 'waited', child_exit: child.status }
      const result = reviewStatusVerifier('cpc-auth', program, parts, event)
      assert.deepEqual(result, observed.review)
      assert.deepEqual(result.binding, {
        name: 'cpc-auth', scope: 'helper:authenticate', adapter: 'hex4-v1', operation: 'spawn-wait',
        code_hash: verifier.slice(2), evidence_tier: 'trusted-external', child_rejection: signature
      })
      assert.deepEqual(result.argv, parts.map(part => [...Buffer.from(hex(part).slice(2))]))
      const rejected = exit === 48 && index === children.length - 1
      assert.deepEqual(result.outcome, rejected
        ? { kind: 'child-rejection', child_exit: 1, parent_exit: 48, protocol: signature }
        : { kind: 'resumed' })
      if (!controls.has(mode)) {
        const changed = Buffer.from(program)
        changed[0] ^= 1
        assert.throws(() => reviewStatusVerifier('cpc-auth', changed, parts, event), /CellDep data hash/)
        for (const operation of ['spawn', 'wait']) {
          const failed = reviewStatusVerifier('cpc-auth', program, parts, { kind: operation + '-failed' })
          assert.deepEqual(failed.outcome, { kind: 'transport-failure', operation, parent_exit: 1 })
        }
        controls.add(mode)
      }
      calls.push({
        pid: observed.pid, wait: observed.wait, outcome: result.outcome, proof_offset: locks[1].offset + cursor,
        argv_bytes: result.argv.map(arg => arg.length)
      })
      cursor += length
    }
    if (exit === 0) {
      assert.equal(children.length, policy.members.length)
      assert.equal(cursor, lock.length)
    } else {
      // A rejected preflight can still have later reservations in the lock.
      assert.equal(exit, 48)
      assert.equal(children.length, writer + 1)
    }
    rows.push({ transaction, step, mode, writer, verifier, exit, lock: log.lock, table: locks[1].table, calls })
  }
  assert.deepEqual([...controls].sort(), ['compiled-source', 'independent'])
  // Delayed probes are reported separately under layouts[].parallel.delayed.
  writeFileSync(join(dir, 'status.json'), JSON.stringify(rows.slice(0, events.length), null, 2) + '\n')
}
