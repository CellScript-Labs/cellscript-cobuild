// SPDX-License-Identifier: MIT
// Independent byte vectors for this policy, including the original signed wallet field.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'

const read = file => JSON.parse(readFileSync(new URL(file, import.meta.url)))
const hex = value => {
  assert.match(value, /^0x(?:[0-9a-f]{2})+$/)
  return value.slice(2)
}
const tag = { mint: '0a000000', burn: '14000000' }
const header = '490000001400000015000000350000003900000001'
const args = '0c000000435341524776310001200000'
const policy = '4353504f4c763100'
const one = '5100000008000000'
const two = '9e0000000c00000055000000'
const wrapper = [
  'b20000001000000055000000b200000041000000',
  'ff0000001000000055000000ff00000041000000',
]
const orders = new Set()
const transactions = new Set()
let material
for (const archive of ['..', '../repeat', 'shared', 'outside', 'overlap/inline', 'overlap/shared', 'overlap/outside']) {
  const { policy: signed } = read(archive + '/policy.json')
  const rows = read(archive + '/groups.json')
  assert.deepEqual(rows.map(row => row.step), ['mint', 'rotate', 'burn'])
  const a = rows[0].groups.mint.script
  const b = rows[2].groups.burn.script
  assert.notEqual(a, b)
  assert.equal(rows[1].groups.burn.script, a)
  assert.equal(rows[1].groups.mint.script, b)
  orders.add(a < b ? 'burn-first' : 'mint-first')
  for (const row of rows) {
    const receipt = signed[row.step]
    assert.equal(receipt.status.status, 'committed')
    assert.equal(row.tx_hash, receipt.tx_hash)
    transactions.add(row.tx_hash)
    const { inputs, witnesses } = receipt.tx
    assert.equal(inputs.length, 1)
    assert.equal(witnesses.length, 2)
    material ??= witnesses[1]
    assert.equal(hex(material).length, 2 * 8193)
    assert.equal(witnesses[1], material)
    const rotation = row.step === 'rotate'
    const actions = rotation ? ['burn', 'mint'] : [row.step]
    const records = actions.map(action => {
      const key = hex(row.groups[action].script)
      assert.equal(key.length, 64)
      return header + key + tag[action] + args
    })
    // Type role and fixed record prefix are identical, so the full script hash orders these records.
    const encoded = policy + (rotation ? two : one) + records.sort().join('')
    assert.equal('0x' + encoded, row.policy)
    const wallet = hex(witnesses[0]).slice(40, 170)
    assert.equal(wallet.length, 130)
    const expected = wrapper[Number(rotation)] + wallet + (rotation ? 'a6000000' : '59000000') + encoded
    assert.equal(hex(witnesses[0]), expected)
    assert.deepEqual(row.witness_lengths, [rotation ? 255 : 178, 8193])
  }
}
assert.equal(transactions.size, 21)
assert.equal(orders.size, 2)
console.log('Verified 21 signed CSARG and CSPOL fixtures in both script-hash orders.')
