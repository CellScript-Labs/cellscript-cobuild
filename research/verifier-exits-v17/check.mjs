// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { reviewNode } from './node.mjs'

const read = name => JSON.parse(readFileSync(join(process.argv[2], name + '.json')))
const verifier = '0x1f55dc1cee96cfee4022a0ce9a6808c4d6056c460625b6f009a529d3c872f1f3'
const revision = readFileSync(new URL('compiler.rev', import.meta.url), 'utf8').trim()

// A single active child at a time. The VM allocates fresh nonzero IDs
// within one Type execution. They can recur on a different transaction.
function reviewChildren (children, accepted, digest, rejected) {
  assert.ok(children.length > 0 && children.length <= accepted.length)
  const ids = new Set()
  for (const [index, child] of children.entries()) {
    assert.ok(Number.isSafeInteger(child.id) && child.id > 0 && !ids.has(child.id))
    ids.add(child.id)
    assert.equal(child.digest, digest)
    const approved = accepted[index]
    for (const key of ['id', 'algorithm', 'key', 'digest']) assert.equal(child[key], approved[key])
    if (rejected && index === children.length - 1) {
      assert.equal(child.status, 1)
      assert.equal(child.proof_bytes, child.algorithm === 0 ? 104 : 96)
      assert.notEqual(child.proof_hash, approved.proof_hash)
    } else {
      assert.equal(child.status, 0)
      assert.deepEqual(child, approved)
    }
  }
}

for (const id of ['a', 'b']) {
  const receipt = read(id)
  const events = read(id + '-events')
  const status = read(id + '-status')
  assert.equal(status.length, events.length)
  const calls = read(id + '-execution')
  const preflight = read(id + '-preflight')
  const final = read(id + '-calls')
  const signed = read(id + '-signed')
  assert.equal(receipt.compiler, revision)
  assert.equal(receipt.verifier, verifier)
  const layouts = read(id + '-layouts')
  reviewNode(receipt, layouts, read(id + '-node'))
  assert.equal(layouts.flatMap(row => row.parallel.delayed).length, 30)
  for (const { parallel, step, mode } of layouts) {
    const policy = receipt[step].sessions.find(row => row.mode === mode)
    assert.equal(parallel.delayed.length, policy.members.length - 1)
    for (const [index, probe] of parallel.delayed.entries()) {
      assert.equal(probe.writer, index)
      assert.equal(probe.exit, 48)
      assert.deepEqual(probe.waits, [...Array(index).fill(0), 1])
      assert.match(probe.transaction, /^0x[0-9a-f]{64}$/)
    }
  }
  assert.equal(events.length, 98)
  assert.equal(events.length, calls.length)
  let probes = 0
  let completed = 0
  let altered = 0
  for (const [index, event] of events.entries()) {
    const call = calls[index]
    const parent = status[index]
    for (const key of ['transaction', 'mode', 'step', 'writer', 'exit', 'verifier']) assert.equal(parent[key], event[key])
    assert.equal(parent.calls.length, event.children.length)
    assert.ok(Number.isSafeInteger(parent.table) && parent.table > 0)
    assert.equal(parent.lock.slot, 1)
    assert.equal(parent.lock.offset, 20)
    assert.ok(Number.isSafeInteger(parent.lock.length) && parent.lock.length > 0 && parent.lock.length <= 408)
    let next = parent.table + parent.lock.offset
    const end = next + parent.lock.length
    for (const [i, child] of event.children.entries()) {
      const checked = parent.calls[i]
      assert.equal(checked.pid, child.id)
      assert.equal(checked.wait, child.status)
      assert.deepEqual(checked.argv_bytes, [2, 2 * child.proof_bytes, 64, 40])
      assert.ok(Number.isSafeInteger(checked.proof_offset) && checked.proof_offset > 0)
      assert.equal(checked.proof_offset, next + (child.algorithm === 0 ? 4 : 0))
      next = checked.proof_offset + child.proof_bytes
      assert.ok(next <= end)
      assert.deepEqual(checked.outcome, child.status === 0 ? { kind: 'resumed' } : {
        kind: 'child-rejection', child_exit: 1, parent_exit: 48,
        protocol: { module: 'cobuild::cryptographic_policy', declaration: 'PolicyError', variant: 'Signature', exit: 48 }
      })
    }
    if (event.exit === 0) assert.equal(next, end)
    for (const key of ['mode', 'step', 'writer', 'transaction', 'exit']) assert.equal(event[key], call[key])
    assert.equal(event.verifier, verifier)
    const committed = final[event.step]
    assert.equal(committed.verifier, verifier)
    assert.equal(committed.call.digest, call.digest)
    const approved = committed.children
    assert.equal(event.altered_exit_rejected, event.writer === 0)
    if (event.altered_exit_rejected) ++altered
    if (event.writer === null) {
      const row = signed[completed++]
      assert.equal(row.step, event.step)
      assert.equal(row.mode, event.mode)
      assert.equal(row.execution.transaction, event.transaction)
      assert.deepEqual(row.execution.children, event.children)
      assert.deepEqual(event.children, approved)
      assert.equal(event.exit, 0)
    } else {
      const row = preflight[probes++]
      assert.equal(row.probe, event.transaction)
      for (const key of ['mode', 'step', 'writer', 'exit', 'verifier']) assert.equal(row[key], event[key])
      assert.ok(Number.isSafeInteger(event.writer) && event.writer >= 0 && event.writer <= approved.length)
      assert.equal(event.exit, event.writer === approved.length ? 0 : 48)
      assert.equal(event.children.length, Math.min(approved.length, event.writer + 1))
      assert.deepEqual(event.children.at(-1), row.last)
    }
    reviewChildren(event.children, approved, call.digest, event.exit === 48)
  }
  assert.equal(probes, 76)
  assert.equal(completed, 22)
  assert.equal(altered, 22)
  assert.equal(probes, preflight.length)
  assert.equal(completed, signed.length)
  // Malformed inputs can fail before the first spawn. A verifier rejection
  // must have exactly one failing child at the end of the observed prefix.
  for (const [label, control] of Object.entries(receipt.controls)) {
    if (control.exit === -31) continue
    const row = final[label]
    assert.equal(row.exit, control.exit)
    assert.equal(row.children.length > 0, control.exit === 48)
    for (const [index, child] of row.children.entries()) {
      assert.equal(child.status, index === row.children.length - 1 ? 1 : 0)
    }
  }
  console.log(id, 'verified', probes, 'preflights,', completed, 'signed runs and', altered, 'altered exit controls')
}
