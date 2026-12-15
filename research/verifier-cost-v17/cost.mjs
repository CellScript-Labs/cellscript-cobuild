// SPDX-License-Identifier: MIT
// Reconcile measured VM images with the signed bytes selected by the node driver.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'

const read = name => JSON.parse(readFileSync(join(process.argv[2], name + '.json'), 'utf8'))
const compiler = readFileSync(new URL('compiler.rev', import.meta.url), 'utf8').trim()
const typeImage = '6a586df76d0b49a973587195a8cf16a86ae2990aeb1254c5a50a2a78ba82af5a'
const verifierImage = '29d74aa3158cf834ca6cd8981775bffdcb830b1b7273448bb25d1cc02191f92c'
const verifierHash = '0x1f55dc1cee96cfee4022a0ce9a6808c4d6056c460625b6f009a529d3c872f1f3'
const approvals = { initialize: 1, migrate: 2, hybrid: 2, rotate: 4, exercise: 2 }
const rows = []
const count = n => {
  assert(Number.isSafeInteger(n) && n >= 0)
  return n
}
function sum (group) {
  const total = group.images.reduce((acc, vm) =>
    acc + count(vm.instruction_cycles) + count(vm.synchronous_syscall_cycles),
  count(group.scheduler_and_loading_cycles))
  assert.equal(total, group.cycles)
  return total
}

for (const id of ['a', 'b']) {
  const deployment = read(id)
  const events = read(id + '-events')
  const receipts = read(id + '-node')
  assert.equal(deployment.compiler, compiler)
  assert.equal(deployment.verifier, verifierHash)
  assert.equal(receipts.length, 5)
  for (const [step, required] of Object.entries(approvals)) {
    const { groups, cycles, tx_hash: raw } = deployment[step]
    assert.equal(groups.length, 2)
    const [lock, type] = groups
    assert.equal(sum(lock) + sum(type), Number(cycles))
    const [parent, ...children] = type.images
    assert.equal(parent.sha256, typeImage)
    assert.equal(parent.elf_bytes, deployment.elf_bytes)
    assert.equal(parent.syscalls['2601'], required)
    assert.equal(parent.syscalls['2602'], required)
    assert.equal(children.length, required)
    for (const child of children) assert.equal(child.sha256, verifierImage)

    const { confirmation } = receipts.find(r => r.step === step)
    assert.equal(confirmation.raw_transaction_hash, raw)
    assert.equal(confirmation.committed, true)
    const signed = confirmation.signed_serialized_transaction_hash
    const final = events.filter(e => e.step === step && e.transaction === signed && e.writer === null)
    assert.equal(final.length, step === 'rotate' ? 6 : 4)
    for (const mode of ['compiled-source', 'independent']) {
      assert.equal(final.filter(e => e.mode === mode).length, final.length / 2)
    }
    for (const event of final) {
      assert.equal(event.exit, 0)
      assert.equal(event.verifier, verifierHash)
      assert.equal(event.children.length, required)
      for (const child of event.children) assert.equal(child.status, 0)
    }
    rows.push({
      id, step, signed, children: required, transaction: Number(cycles), lock: lock.cycles,
      type: type.cycles, parentInstructions: parent.instruction_cycles,
      parentSyscalls: parent.synchronous_syscall_cycles,
      childExecution: children.reduce((n, v) => n + v.instruction_cycles + v.synchronous_syscall_cycles, 0),
      schedulingAndLoading: type.scheduler_and_loading_cycles,
    })
  }
}
assert.equal(new Set(rows.map(row => row.signed)).size, 10)
const totals = {}
for (const key of Object.keys(rows[0])) {
  if (typeof rows[0][key] === 'number') totals[key] = rows.reduce((sum, row) => sum + row[key], 0)
}
console.log(JSON.stringify({ compiler, totals, rows }, null, 2))
