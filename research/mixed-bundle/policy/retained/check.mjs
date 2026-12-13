// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { createHash } from 'node:crypto'

const read = path => JSON.parse(readFileSync(path, 'utf8'))
const [profile, archive] = process.argv.slice(2)
const expected = read(archive + '/identities.json').current
const meta = read('target/policy/build/main.elf.meta.json')
const manifest = read('target/policy/sdk/cellscript-builder-manifest.json')
const receipt = read(archive + '/policy.json')
const hash = createHash('sha256').update(readFileSync('target/policy/build/main.elf')).digest('hex')
assert.equal('0x' + hash, receipt.sha256[1])
assert.equal(receipt.code_hashes[1], '0x' + manifest.artifact_hash)
assert.equal(expected.parameter, 'length')
assert.deepEqual(meta.functions.map(x => x.name), profile === 'inline' ? [] : ['check_material'])
assert.deepEqual(meta.runtime.policy_artifact, expected.policy)
assert.deepEqual(manifest.policy_artifact, expected.policy)
assert.equal(meta.runtime.proof_plan.length, expected.proof_records)
assert.deepEqual(Object.fromEntries(meta.actions.map(x => [x.name, x.effects])), expected.effects)
for (const [key, value] of Object.entries(expected.identity)) assert.equal(manifest[key], value, key)
for (const action of meta.actions) {
  assert.deepEqual(action.params.map(p => [p.name, p.ty, p.source]), [['length', 'u32', 'witness']])
}
console.log(profile, hash, expected.proof_records)

const live = process.argv[4]
if (live) {
  const rows = read(live + '/groups.json')
  const reviewed = read(archive + '/groups.json')
  assert.equal(rows.length, 3)
  for (const [i, row] of rows.entries()) {
    const prior = reviewed[i]
    assert.notEqual(row.tx_hash, prior.tx_hash)
    assert.notEqual(row.groups.lock.script, prior.groups.lock.script)
    for (const key of ['step', 'policy', 'material_digest', 'witness_lengths']) {
      assert.deepEqual(row[key], prior[key])
    }
    for (const action of ['mint', 'burn']) assert.deepEqual(row.groups[action], prior.groups[action])
  }
}
