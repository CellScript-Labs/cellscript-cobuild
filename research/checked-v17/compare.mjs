// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'

const [reference, trial] = process.argv.slice(2)
const read = (root, name) => JSON.parse(readFileSync(join(root, name + '.json')))
const revision = readFileSync(new URL('compiler.rev', import.meta.url), 'utf8').trim()
if (reference === '--guest') {
  const meta = JSON.parse(readFileSync(trial + '.meta.json'))
  assert.equal(meta.artifact_hash, '7448d9c6d63336049c39f738d2b90e61cb14e27093c675033cff00d40bd484c2')
  process.exit(0)
}
const deployments = new Set()
const steps = ['initialize', 'migrate', 'hybrid', 'rotate', 'exercise']

// Different deployments have different resolved bytes. The driver replays
// the actual request and digest for each one before this cross-run comparison.
function path (row) {
  const { descriptor, digest, transaction, ...rest } = row
  assert.match(descriptor, /^[0-9a-f]{64}$/)
  for (const value of [digest, transaction]) assert.match(value, /^0x[0-9a-f]{64}$/)
  return rest
}

for (const id of ['a', 'b']) {
  const before = read(reference, id)
  const after = read(trial, id)
  assert.equal(after.compiler, revision)
  for (const key of ['node', 'genesis', 'verifier', 'elf', 'elf_bytes']) assert.equal(after[key], before[key])
  deployments.add(after.deployment.tx_hash)
  assert.notEqual(after.deployment.tx_hash, before.deployment.tx_hash)
  assert.equal(Object.keys(after.controls).length, 22)
  for (const [name, old] of Object.entries(before.controls)) {
    for (const field of ['exit', 'location', 'code']) assert.equal(after.controls[name][field], old[field], name)
  }
  for (const step of steps) {
    const current = after[step]
    assert.equal(current.status.status, 'committed')
    assert.notEqual(current.tx_hash, before[step].tx_hash)
    const image = current.groups[1].images[0]
    const prior = before[step].groups[1].images[0]
    for (const key of ['sha256', 'elf_bytes', 'stack_bytes', 'syscalls']) assert.deepEqual(image[key], prior[key], step)
    assert.equal(image.syscalls['2051'], 7)
  }
  const calls = read(trial, id + '-execution')
  assert.equal(calls.length, 98)
  for (const mode of ['compiled-source', 'independent']) assert.equal(calls.filter(r => r.mode === mode).length, 49)
  assert.deepEqual(calls.map(path), read(reference, id + '-execution').map(path))
}
assert.equal(deployments.size, 2)
console.log('Matched 196 call records, ten Type images and 44 refusals against the previous wallet trial.')
