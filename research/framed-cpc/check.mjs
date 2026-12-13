// SPDX-License-Identifier: MIT
import { readFileSync } from 'node:fs'
import assert from 'node:assert/strict'

const load = file => JSON.parse(readFileSync(file, 'utf8'))
const budget = load(new URL('budgets.json', import.meta.url))
const receipts = process.argv.slice(2).map(load)
assert.equal(receipts.length, 2)
assert.equal(new Set(receipts.map(r => r.elf)).size, 1)
assert.equal(new Set(receipts.map(r => r.deployment.tx_hash)).size, 2)
assert.equal(new Set(receipts.flatMap(r => r.owners.map(k => Buffer.from(k).subarray(0,20).toString('hex')))).size, 12)
assert.equal(new Set(receipts.map(r => r.initialize.sessions[0].policy)).size, 2)
const widths = [[107], [107,96], [96,107], [107,96,108,96], [108,96]]
const outcomes = new Map([
  [43, ['unsupported version', 'unknown algorithm']],
  [44, ['stale revision', 'skipped revision']],
  [45, ['algorithm downgrade']],
  [47, ['zero extent', 'short frame', 'long frame', 'overflow', 'missing outgoing algorithm', 'changed second length']],
  [48, ['truncated DER', 'missing initial proof', 'missing incoming algorithm', 'missing incumbent Schnorr',
    'old ECDSA', 'old Schnorr', 'new ECDSA', 'new Schnorr', 'replayed proofs', 'swapped authorities']],
  [-31, ['stale wallet']]
])

for (const r of receipts) {
  assert.equal(Object.keys(r.controls).length, 22)
  for (const [exit, labels] of outcomes) {
    for (const label of labels) assert.equal(r.controls[label].exit, exit, label)
  }
  const steps = budget.steps.map(name => r[name])
  assert.equal(new Set(steps.map(t => t.sessions[0].policy)).size, 1)
  assert.equal(new Set(steps.map(t => t.sessions[0].context)).size, 5)
  for (const [i, step] of steps.entries()) {
    assert.equal(step.status.status, 'committed')
    assert.ok(Number(step.cycles) <= budget.transaction_cycles[i])
    const [dev, arch] = step.sessions
    assert.equal(dev.mode, 'compiled-source')
    assert.deepEqual({...dev,mode:'independent'}, arch)
    const [wallet, type] = step.groups
    assert.equal(type.cycles + wallet.cycles, Number(step.cycles))
    assert.equal(type.images.length, dev.members.length + 1)
    assert.equal(type.images[0].code_dep, 3)
    assert.ok(type.images[0].elf_bytes <= budget.parent_elf_bytes)
    assert.ok(type.images[0].stack_bytes <= budget.parent_stack_bytes)
    for (const child of type.images.slice(1)) {
      assert.equal(child.code_dep, 2)
      assert.ok(child.elf_bytes <= budget.child_elf_bytes)
      assert.ok(child.stack_bytes <= budget.child_stack_bytes)
    }
    for (const group of step.groups) {
      const cost = group.images.reduce((sum, row) => sum + row.instruction_cycles + row.synchronous_syscall_cycles, 0)
      assert.equal(cost + group.scheduler_and_loading_cycles, group.cycles)
    }
    const data = Buffer.from(step.tx.witnesses[1].slice(2), 'hex')
    assert.deepEqual([0,4,8,12,16].map(k => data.readUInt32LE(k)), [data.length,16,data.length,data.length,data.length-20])
    let cursor = 20
    assert.equal(dev.members.length, widths[i].length)
    for (const [j, member] of dev.members.entries()) {
      const width = widths[i][j]
      assert.equal(member.verifier, r.verifier)
      if (width === 96) {
        assert.equal(member.algorithm, 7)
        assert.deepEqual(member.encoding, {kind:'fixed', bytes:96})
      } else {
        assert.equal(member.algorithm, 0)
        assert.deepEqual(member.encoding, {kind:'u32-le', minimum:41, maximum:104})
        assert.equal(data.readUInt32LE(cursor), width - 4)
        assert.ok([2,3].includes(data[cursor+4]))
        assert.equal(data[cursor+37], 0x30)
        assert.equal(data[cursor+38], width - 39)
      }
      cursor += width
    }
    assert.equal(cursor, data.length)
    console.log(budget.steps[i],Number(step.cycles),type.cycles,wallet.cycles,data.length)
  }
}
console.log('Two CPC deployments, ten transitions, 44 refusals and both signing modes verified.')
