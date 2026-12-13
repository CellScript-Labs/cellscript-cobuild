// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'

const measurements = readFileSync(process.argv[2])
const actual = JSON.parse(measurements)
const prior = JSON.parse(readFileSync(process.argv[3], 'utf8'))
assert.equal(actual.length, 152)
assert.equal(prior.length, actual.length)
let matched = 0
for (const [i, row] of actual.entries()) {
  const { personalized, ordinary, ...current } = row
  assert.deepEqual(current, prior[i])
  assert.ok(personalized.cycles > 0 && personalized.instructions > 0)
  if (current.domain !== 'ckb-default-hash') {
    assert.equal(ordinary, undefined)
    continue
  }
  assert.deepEqual(personalized.syscalls, ordinary.syscalls)
  const delta = key => personalized[key] - ordinary[key]
  assert.deepEqual({
    cycles: delta('cycles'),
    instructions: delta('instructions'),
    compute: delta('instruction_cycles'),
    synchronous: delta('syscall_cycles'),
    schedulingAndLoading: delta('scheduler_cycles'),
    stack: delta('stack'),
    touchedPagesBytes: delta('pages_bytes'),
    elf: current.elf - current.ordinary_elf
  }, {
    cycles: 995, instructions: 369, compute: 717, synchronous: 0,
    schedulingAndLoading: 278, stack: 272, touchedPagesBytes: 0, elf: 1112
  })
  matched++
}
assert.equal(matched, 62)
assert.equal(createHash('sha256').update(measurements).digest('hex'),
  'a22a79f205f4c38065bfea0f46030765e4476909af60173e5bd0b4d1050bedd0')
console.log('Verified 152 digest and descriptor cases. All 62 matched pairs reproduce the recorded overhead.')
