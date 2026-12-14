// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'

const sha256 = '6a586df76d0b49a973587195a8cf16a86ae2990aeb1254c5a50a2a78ba82af5a'
const code = '0x7448d9c6d63336049c39f738d2b90e61cb14e27093c675033cff00d40bd484c2'
const load = path => JSON.parse(readFileSync(path))
const [reference, trial] = process.argv.slice(2)

if (reference === '--guest') {
  assert.equal(createHash('sha256').update(readFileSync(trial)).digest('hex'), sha256)
  assert.equal('0x' + load(trial + '.meta.json').artifact_hash, code)
  console.log('Checked the policy ELF and CKB code hash.')
} else {
  const deployments = new Set()
  const steps = ['initialize', 'migrate', 'hybrid', 'rotate', 'exercise']
  const revision = readFileSync(new URL('compiler.rev', import.meta.url), 'utf8').trim()
  for (const id of ['a', 'b']) {
    const before = load(join(reference, id + '.json'))
    const after = load(join(trial, id + '.json'))
    assert.equal(after.compiler, revision)
    assert.equal(after.elf, code)
    assert.equal(after.elf_bytes, 24448)
    assert.equal(before.elf_bytes, 24424)
    let instructions = 0
    let priorInstructions = 0
    assert.notEqual(before.elf, after.elf)
    for (const key of ['node', 'genesis', 'verifier']) assert.equal(after[key], before[key])
    assert.notEqual(after.deployment.tx_hash, before.deployment.tx_hash)
    deployments.add(after.deployment.tx_hash)
    assert.equal(Object.keys(after.controls).length, 22)
    assert.deepEqual(Object.keys(after.controls).sort(), Object.keys(before.controls).sort())
    for (const [name, control] of Object.entries(after.controls)) {
      const old = before.controls[name]
      assert.equal(control.exit, old.exit, name)
      assert.equal(control.location, old.location, name)
      assert.equal(control.code, old.code === before.elf ? code : old.code, name)
    }
    for (const step of steps) {
      const current = after[step]
      assert.notEqual(current.tx_hash, before[step].tx_hash)
      assert.equal(current.status.status, 'committed')
      const image = current.groups[1].images[0]
      assert.equal(image.sha256, sha256)
      assert.equal(image.elf_bytes, after.elf_bytes)
      const prior = before[step].groups[1].images[0]
      const expected = {...prior.syscalls}
      expected['2074']++
      expected['2081'] -= 2
      assert.deepEqual(image.syscalls, expected, step)
      assert.equal(image.stack_bytes, 17872)
      assert.equal(image.stack_bytes, prior.stack_bytes)
      instructions += image.instructions
      priorInstructions += prior.instructions
    }
    console.log(id, 'parent instructions', priorInstructions, 'to', instructions)
  }
  assert.equal(deployments.size, 2)
  console.log('Checked two distinct deployments, ten signed transitions and 44 rejection codes, locations and deployed programs.')
}
