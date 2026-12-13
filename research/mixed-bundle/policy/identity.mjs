// SPDX-License-Identifier: MIT
// Both SDKs accept a u32. The business interpretations differ by one.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { bind } from './bind.mjs'
import * as deployed from '../../../target/policy/sdk/src/index.ts'
import * as candidate from '../../../target/policy-index/sdk/src/index.ts'

const read = name => JSON.parse(readFileSync(new URL(name, import.meta.url), 'utf8'))
const hashes = ['interface_hash', 'typed_semantics_hash', 'runtime_abi_hash', 'artifact_hash']
function profile(dir, parameter) {
  const path = '../../../target/' + dir + '/'
  const manifest = read(path + 'sdk/cellscript-builder-manifest.json')
  const metadata = read(path + 'build/main.elf.meta.json')
  const policy = metadata.runtime.policy_artifact
  assert.deepEqual(policy, manifest.policy_artifact)
  assert.equal(policy.max_witness_bytes, 4096)
  assert.equal(policy.payload_abi, 'cellscript-policy-witness-v1')
  assert.equal(policy.placement_field, 'input_type')
  assert.deepEqual(policy.declaration.actions, [{tag: 10, action: 'mint'}, {tag: 20, action: 'burn'}])
  for (const name of hashes) {
    assert.match(manifest[name], /^[0-9a-f]{64}$/)
    if (name !== 'runtime_abi_hash') assert.equal(manifest[name], metadata[name])
  }
  const effects = {}
  for (const action of metadata.actions) {
    assert.deepEqual(action.params.map(x => [x.name, x.ty, x.source]), [[parameter, 'u32', 'witness']])
    effects[action.name] = action.effects
  }
  return { policy, parameter, effects, proof_records: metadata.runtime.proof_plan.length,
    identity: Object.fromEntries(hashes.map(k => [k, manifest[k]])) }
}
const current = profile('policy', 'length')
const next = profile('policy-index', 'last_index')
const receipt = read('policy.json')
const history = read('groups.json')
const active = receipt.policy.rotate.tx.outputs[0].type
assert.equal(active.hash_type, 'data2')
assert.equal(active.code_hash, receipt.code_hashes[1])
assert.equal(active.code_hash, '0x' + current.identity.artifact_hash)
assert.deepEqual(current.policy, next.policy)
const checked = identity => bind({...identity, policy_artifact: current.policy}, active.code_hash)
checked(current.identity)
assert.throws(() => bind({...current.identity, policy_artifact: current.policy}, '0x' + next.identity.artifact_hash), /deployment/)
for (const k of hashes) {
  assert.notEqual(current.identity[k], next.identity[k])
  assert.throws(() => checked({...current.identity, [k]: next.identity[k]}), { message: new RegExp(k) })
}
const rotate = history[1]
assert.equal(rotate.step, 'rotate')
assert.equal(history[0].groups.mint.script, rotate.groups.burn.script)
assert.equal(history[2].groups.burn.script, rotate.groups.mint.script)
assert.notEqual(rotate.groups.burn.script, rotate.groups.mint.script)
function encode(sdk, value) {
  const records = ['burn', 'mint'].map(name => sdk.createPolicyWitnessRecord(
    name, Buffer.from(rotate.groups[name].script.slice(2), 'hex'), sdk.encodeEntryWitness('action', name, [value])))
  return '0x' + Buffer.from(sdk.encodePolicyWitnessBundle(records)).toString('hex')
}
assert.equal(encode(deployed, 8193), rotate.policy)
assert.equal(encode(candidate, 8193), rotate.policy)
assert.notEqual(encode(candidate, 8192), rotate.policy)
console.log(JSON.stringify({current, next}, null, 2))
