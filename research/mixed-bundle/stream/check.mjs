// SPDX-License-Identifier: MIT
// Compare the builders to the physical signed records and check both proof inventories.
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {createHash} from 'node:crypto'

const json = path => JSON.parse(readFileSync(path, 'utf8'))
const sha = path => '0x' + createHash('sha256').update(readFileSync(path)).digest('hex')
const lab = 'research/mixed-bundle/stream'
const deployed = json(`${lab}/stream.json`)
const observed = json(`${lab}/stream-groups.json`)
const earlier = json('docs/stream-groups.json')
const summary = []
for (const arm of ['native', 'extra']) {
  const native = arm === 'native'
  const action = native ? 'verify' : 'via_extra'
  const base = `target/stream-${arm}-review`
  const original = `target/artifacts/stream${native ? '' : '-extra'}.elf`
  const old = json(original + '.meta.json')
  const meta = json(`${base}/metadata.json`)
  const ordinary = json(`${base}/ordinary.json`)
  const ledger = json(`${base}/evidence.json`)
  const inspect = m => {
    const plan = m.runtime.proof_plan
    for (const row of plan) {
      assert.ok(row.on_chain_checked && row.status === 'ckb-runtime' && row.codegen_coverage_status === 'covered')
    }
    const hashes = plan.filter(row => row.feature.startsWith('witness-bounded-raw-blake2b:'))
    assert.equal(hashes.length, 1)
    return {schema: m.metadata_schema_version, records: plan.length, material: hashes[0].feature}
  }
  assert.deepEqual(meta.runtime.proof_plan, ordinary.runtime.proof_plan)
  assert.deepEqual(meta.actions[0].effects, old.actions[0].effects)
  assert.deepEqual(meta.actions[0].effects, ordinary.actions[0].effects)
  assert.equal(meta.actions[0].effects.context_reads.length, 7)
  assert.equal(meta.typed_semantics.foundation.entry_contract.exact_entry, `action:${action}`)
  assert.equal(sha(`${base}/receipt.elf`), deployed.sha256[native ? 2 : 3])
  assert.deepEqual(ledger.map(e => e.step), ['mint', 'burn'])
  const proof = {arm, old: inspect(old), current: inspect(meta), effects: meta.actions[0].effects}
  assert.equal(proof.old.material, 'witness-bounded-raw-blake2b:Witness#0')
  assert.equal(proof.current.material, 'witness-bounded-raw-blake2b:Witness#' + (native ? '$ckb_cell_count' : '$tmp'))
  summary.push(proof)
  for (const mode of ['developer', 'architect']) {
    const sdk = await import(`../../../${base}/${mode}-sdk/src/index.ts`)
    const encoder = await import(`../../../target/stream-native-review/${mode}-sdk/src/index.ts`)
    assert.equal(sdk.entryWitnessContracts.entries.length, 1)
    assert.equal(sdk.entryWitnessContracts.entries[0].name, action)
    if (!native) assert.equal(sdk.encodeEntryWitness('action', action, []).length, 0)
    for (const e of ledger) {
      const match = r => r.profile === arm && r.step === e.step
      const now = observed.find(match)
      const prior = earlier.find(match)
      const tx = deployed.stream[arm][e.step].commit.tx
      const manifest = json(`${base}/${e.step}-${mode}.json`)
      const slots = manifest.transaction.witnesses
      assert.equal(e[mode], mode === 'developer' ? 'compiled-source' : 'independent')
      assert.equal(e.transaction, now.tx_hash)
      assert.equal(e.bytes, now.tx_bytes)
      assert.equal(now.type.elf_sha256, deployed.sha256[native ? 2 : 3])
      assert.equal(prior.type.elf_sha256, sha(original))
      assert.equal(now.material_digest, prior.material_digest)
      assert.deepEqual(e.slot_sizes, native ? [133, 8193] : [81, 44, 8193])
      assert.deepEqual(now.witness_lengths, e.slot_sizes)
      assert.deepEqual(prior.witness_lengths, e.slot_sizes)
      assert.equal(e.entry_witness, native ? 0 : null)
      assert.equal(e.stale_commitment_rejections_per_mode, native ? 1 : 3)
      const entry = encoder.encodeEntryWitness('action', 'verify', [now.type.script, e.step === 'mint' ? 1 : 2])
      assert.equal(entry.length, 44)
      assert.equal(native ? slots[0].input_type_bytes : slots[1].raw.bytes, '0x' + Buffer.from(entry).toString('hex'))
      assert.equal(slots.length, tx.witnesses.length)
      for (let i = native ? 1 : 0; i < slots.length; i++) assert.equal(slots[i].raw.bytes, tx.witnesses[i])
    }
  }
}
console.log(JSON.stringify(summary, null, 2))
