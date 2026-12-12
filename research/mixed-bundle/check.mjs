// SPDX-License-Identifier: MIT
import {readFileSync} from 'node:fs'
import assert from 'node:assert/strict'
import * as developer from '../../target/mixed-review/developer-sdk/src/index.ts'
import * as architect from '../../target/mixed-review/architect-sdk/src/index.ts'
const json = path => JSON.parse(readFileSync(path, 'utf8'))
const traces = json('docs/mixed-groups.json')
const sender = json('docs/mixed.json').mixed
for (const [mode, sdk] of [['developer', developer], ['architect', architect]]) {
  for (const [name, slot, action, tx] of [
    ['mint', 1, 1, sender.issued.tx],
    ['burn', 0, 2, sender.redeemed.tx],
    ['reversed', 1, 2, sender.rejected[4].tx]
  ]) {
    const expected = traces.steps[action - 1].native_type.script
    const entry = sdk.encodeEntryWitness('action', 'verify', [expected, action])
    const encoded = '0x' + Buffer.from(entry).toString('hex')
    const doc = json(`target/mixed-review/${name}-${mode}.json`)
    const slots = doc.transaction.witnesses
    assert.equal(slots[slot].input_type_bytes, encoded)
    assert.equal(slots[1 - slot].raw.bytes, tx.witnesses[1 - slot])
    if (action === 2) assert.equal(slots[2].raw.bytes, encoded)
    const claim = doc.witnesses.find(c => c.field === 'input_type')
    assert.equal(claim.index === slot, name !== 'reversed')
  }
}

const saved = json('research/mixed-bundle/readers.json')
for (const profile of ['extra', 'custom']) {
  const root = `target/${profile}-review`
  const evidence = json(`${root}/evidence.json`)
  const metadata = json(`${root}/metadata.json`)
  assert.ok(metadata.actions[0].effects.context_reads.some(r => r.source.kind === 'input' && r.access === 'witness'))
  for (const mode of ['developer', 'architect']) {
    const sdk = await import(`../../${root}/${mode}-sdk/src/index.ts`)
    const [entry] = sdk.entryWitnessContracts.entries
    assert.deepEqual(entry, {kind: 'action', name: 'verify', params: []})
    assert.equal(sdk.encodeEntryWitness('action', 'verify', []).length, 0)
    for (const name of ['mint', 'burn']) {
      const row = evidence.find(r => r.step === name)
      assert.equal(row.entry_witness, null)
      assert.equal(row.stale_commitment_rejections_per_mode, 2)
      const bound = json(`${root}/${name}-${mode}.json`)
      const slots = bound.transaction.witnesses
      const tx = saved[profile][name].commit.tx
      assert.equal(slots.length, 2)
      assert.deepEqual(slots.map(s => s.raw.bytes), tx.witnesses)
      assert.ok(bound.witnesses.every(w => w.field === 'raw'))
      assert.equal(bound.roles[0].location, name === 'mint' ? 'output' : 'input')
      assert.equal(bound.roles[0].index, 0)
      assert.equal(row.transaction, saved[profile][name].commit.tx_hash)
      const [first, extra] = slots.map(s => Buffer.from(s.raw.bytes.slice(2), 'hex'))
      assert.equal(first.readUInt32LE(0), profile === 'custom' ? 0xff000001 : 0xff000002)
      if (profile === 'custom') {
        assert.deepEqual(row.slot_sizes, [189, 18])
        assert.equal(extra.toString(), 'additional witness')
      } else {
        assert.deepEqual(row.slot_sizes, [81, 44])
        assert.equal(extra.subarray(0, 8).toString(), 'CSARGv1\0')
        assert.equal(extra.readUInt32LE(40), name === 'mint' ? 1 : 2)
      }
    }
  }
}
