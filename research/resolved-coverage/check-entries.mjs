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
