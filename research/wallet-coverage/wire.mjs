// SPDX-License-Identifier: MIT
// Only the pinned local CKB JSON schema used in this study.
import {strict as assert} from 'node:assert'

const cat = Buffer.concat
export const bytes = s => {
  assert.match(s, /^0x(?:[0-9a-f]{2})*$/)
  return Buffer.from(s.slice(2), 'hex')
}
const word = n => {
  const b = Buffer.alloc(4)
  b.writeUInt32LE(Number(n))
  return b
}
const wide = n => {
  const b = Buffer.alloc(8)
  b.writeBigUInt64LE(BigInt(n))
  return b
}
function table(parts) {
  let offset = 4 + parts.length * 4
  const offsets = parts.map(p => {
    const current = word(offset)
    offset += p.length
    return current
  })
  return cat([word(offset), ...offsets, ...parts])
}
const list = parts => cat([word(parts.length), ...parts])
const raw = s => {
  const data = bytes(s)
  return cat([word(data.length),data])
}
const point = p => cat([bytes(p.tx_hash),word(p.index)])
function tag(name, values) {
  assert.ok(Object.hasOwn(values, name))
  return Buffer.of(values[name])
}
export const script = s => table([
  bytes(s.code_hash),tag(s.hash_type,{data:0,type:1,data1:2,data2:4}),raw(s.args)
])
const output = cell => table([wide(cell.capacity),script(cell.lock),cell.type ? script(cell.type) : Buffer.alloc(0)])
export function pack(tx) {
  const body = table([
    word(tx.version),
    list(tx.cell_deps.map(d => cat([point(d.out_point),tag(d.dep_type,{code:0,dep_group:1})]))),
    list(tx.header_deps.map(bytes)),
    list(tx.inputs.map(i => cat([wide(i.since),point(i.previous_output)]))),
    table(tx.outputs.map(output)),table(tx.outputs_data.map(raw))
  ])
  return table([body,table(tx.witnesses.map(raw))])
}

export function resolve(tx, previous) {
  return tx.inputs.map(({previous_output:p}) => {
    const parent = previous.find(v => v.tx_hash === p.tx_hash)?.tx
    assert.ok(parent, p.tx_hash)
    const i = Number(p.index)
    return {out_point:point(p), output:output(parent.outputs[i]), data:bytes(parent.outputs_data[i])}
  })
}
