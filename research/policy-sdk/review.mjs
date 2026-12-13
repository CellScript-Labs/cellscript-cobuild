// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {join} from 'node:path'
import {pathToFileURL} from 'node:url'

const [dir, receipt, wallets] = process.argv.slice(2)
const sdk = await import(pathToFileURL(join(dir, 'src/index.ts')))
const json = p => JSON.parse(readFileSync(p))
const r = json(receipt), wallet = json(wallets)
const genesisHash = '0xb1308c5915db1ae2ed1511f83daf95224bbdef11e226d7054b5720b9efee90d5'
const verifier = '0x1f55dc1cee96cfee4022a0ce9a6808c4d6056c460625b6f009a529d3c872f1f3'
const policyCode = '0xa62359ed1c1c455db5398a82f90c81bda3575d6a6adc6ca9e9e7819e352d75d0'
assert.equal(r.compiler, readFileSync(new URL("./compiler.rev", import.meta.url), "utf8").trim())
assert.equal(Object.keys(r.controls).length, 22)
assert.equal(r.node, 'f7fa4436737756f97a24e254f22c13a36316ecea')
assert.equal(r.genesis, genesisHash)
assert.equal(r.verifier, verifier)
assert.equal(r.elf, policyCode)
assert.equal(wallet.length, 5)

const bytes = x => {
  assert.match(x, /^0x(?:[\da-f]{2})*$/)
  return Buffer.from(x.slice(2), 'hex')
}
const hex = b => '0x' + Buffer.from(b).toString('hex')
const hash = b => Buffer.from(sdk.reviewSigningMessage(b, {
  mode: {kind:'blake2b256', personalization:[...Buffer.from('ckb-default-hash')]},
  parts: [{frame:'raw', span:{offset:0, length:b.length}}], prefix:[], suffix:[]
}).message.digest)
const u32 = n => { const b = Buffer.alloc(4); b.writeUInt32LE(n); return b }
const u64 = n => { const b = Buffer.alloc(8); b.writeBigUInt64LE(BigInt(n)); return b }
const vec = b => Buffer.concat([u32(b.length), b])
function table(...fields) {
  let offset = 4 + 4 * fields.length
  const offsets = fields.map(f => { const start = offset; offset += f.length; return u32(start) })
  return Buffer.concat([u32(offset), ...offsets, ...fields])
}
function script(s) {
  if (!s) return Buffer.alloc(0)
  assert.ok(['data', 'data2'].includes(s.hash_type))
  return table(bytes(s.code_hash), Buffer.of(s.hash_type === 'data' ? 0 : 4), vec(bytes(s.args)))
}
function resolve(parent, index) {
  const cell = parent.tx.outputs[index]
  return {
    out_point: Buffer.concat([bytes(parent.tx_hash), u32(index)]),
    output: table(u64(cell.capacity), script(cell.lock), script(cell.type)),
    data: bytes(parent.tx.outputs_data[index])
  }
}
function decode(data) {
  const b = Buffer.from(data)
  assert.equal(b.length, 88)
  assert.equal(b.readBigUInt64LE(), 1n)
  const mask = b.readBigUInt64LE(16)
  assert.ok(mask > 0n && mask <= 3n)
  const members = []
  for (const [i, algorithm] of [0,7].entries()) {
    const key = b.subarray(24 + i*32, 56 + i*32)
    assert.ok(key.subarray(20).every(v => v === 0))
    assert.equal(key.some(Boolean), Boolean(mask & (1n << BigInt(i))))
    if (key.some(Boolean)) members.push({
      algorithm, key:hex(key), verifier,
      encoding: algorithm === 0 ? {kind:'u32-le', minimum:41, maximum:104} : {kind:'fixed', bytes:96}
    })
  }
  return {revision:b.readBigUInt64LE(8), members}
}
const typeHash = hex(hash(script({code_hash:policyCode, hash_type:'data2', args:r.deployment.tx_hash})))
const trust = {chainId:'ckb_integration_test', genesisHash, typeHash, rotation:{from:0, to:7}}
const assembled = {kind:'assembled'}
const steps = ['initialize','migrate','hybrid','rotate','exercise']
const flip = (b, i) => { const dup = Buffer.from(b); dup[i] ^= 1; return dup }
let parent = r.deployment
let mode, approvals = 0, rejected = 0
function reject(task) { assert.throws(task); rejected++ }

for (const [i, step] of steps.entries()) {
  const tx = r[step]
  assert.equal(tx.status.status, "committed")
  const index = i ? 0 : 2
  const spent = resolve(parent, index)
  const packed = bytes('0x' + wallet[i].packed)
  const raw = packed.subarray(12, packed.readUInt32LE(8))
  const [head, extra] = tx.tx.witnesses.map(bytes)
  const packageTx = (h, w) => table(raw, table(vec(h), vec(w)))
  assert.deepEqual(packed, packageTx(head, extra))
  const review = (p=packed, input=spent, anchor=trust, reader=decode, layout=assembled) =>
    sdk.reviewCpcTransition(p, input, anchor, reader, layout)
  const got = review()
  mode ??= got.mode
  if (dir.endsWith("/developer-sdk")) assert.equal(mode, "compiled-source")
  if (dir.endsWith("/architect-sdk")) assert.equal(mode, "independent")
  assert.equal(got.mode, mode)
  const expected = tx.sessions.find(s => s.mode === mode)
  for (const k of ['policy', 'members', 'digest', 'descriptor', 'context'])
    assert.deepEqual(got[k], expected[k], step + ' ' + k)
  assert.equal(got.rawHash, tx.tx_hash)
  assert.equal(got.next.revision, BigInt(i))
  assert.deepEqual(got.previous, i ? decode(spent.data) : null)
  assert.deepEqual(got.next, decode(bytes(tx.tx.outputs_data[0])))
  const lockHash = hash(script(parent.tx.outputs[index].lock))
  const secp = p => hex(sdk.reviewResolvedLockMessage(p, [spent], lockHash, {kind:'secp-sighash'}).digest)
  assert.equal(secp(packed), expected.wallet)
  let offset = 0
  const limits = expected.members.map(({encoding:e}, writer) => {
    const length = e.kind === 'fixed' ? 96 : 4 + extra.readUInt32LE(20 + offset)
    const minimum = e.kind === 'fixed' ? 96 : 45, maximum = e.kind === 'fixed' ? 96 : 108
    assert.deepEqual(got.ranges[writer], {writer, offset, length, minimum, maximum})
    offset += length
    return maximum
  })
  approvals += limits.length
  assert.equal(offset + 20, extra.length)
  const proofSlot = b => table(vec(b), Buffer.alloc(0), Buffer.alloc(0))
  for (const widths of [limits.map(() => 1), limits]) {
    const slot = proofSlot(Buffer.alloc(widths.reduce((a,b) => a+b, 0)))
    const proposal = packageTx(Buffer.from(head).fill(0,20,85), slot)
    const layout = {kind:'reservations', widths}
    const planned = review(proposal, spent, trust, decode, layout)
    assert.deepEqual(planned.ranges.map(p => p.length), widths)
    assert.deepEqual({...planned, ranges:got.ranges}, got)
    reject(() => review(flip(proposal, proposal.length - 1), spent, trust, decode, layout))
    reject(() => review(proposal, spent, trust, decode, {...layout, widths:widths.slice(1)}))
  }
  for (const anchor of [{...trust, chainId:'other'}, {...trust, genesisHash:verifier}]) {
    const changed = review(packed, spent, anchor)
    assert.notEqual(changed.context, got.context)
    assert.equal(changed.digest, got.digest)
  }
  const altered = flip(packed, packed.length - 1)
  assert.deepEqual(review(altered), got)
  assert.notEqual(secp(altered), expected.wallet)
  reject(() => review(packed, spent, {...trust, typeHash:verifier}))
  reject(() => review(packed, {...spent, out_point:flip(spent.out_point, 32)}))
  reject(() => review(packed, {...spent, output:flip(spent.output, 16)}))
  reject(() => review(packed, {...spent, output:flip(spent.output, 40)}))
  reject(() => review(packed, {...spent, data:i ? flip(spent.data, 0) : Buffer.of(1)}))
  reject(() => review(packageTx(head, proofSlot(extra.subarray(20, -1)))))
  reject(() => review(packageTx(head, proofSlot(Buffer.concat([extra.subarray(20), Buffer.of(1)])))))
  reject(() => review(packed, spent, trust, b => {
    const state = decode(b)
    if (state.revision === BigInt(i)) state.revision++
    return state
  }))
  if (step === 'migrate') {
    reject(() => review(packed, spent, {...trust, rotation:null}))
    reject(() => review(packed, spent, trust, b => {
      const state = decode(b)
      state.members[0].key = got.previous.members[0].key
      return state
    }))
  }
  if (step === 'exercise') {
    for (const patch of [{verifier:policyCode}, {encoding:{kind:'fixed', bytes:96}}])
      reject(() => review(packed, spent, trust, b => {
        const state = decode(b)
        if (state.revision === 4n) Object.assign(state.members[0], patch)
        return state
      }))
  }
  parent = tx
}
console.log(JSON.stringify({mode, typeHash, signed:steps.length, approvals, reservations:2*steps.length, rejected}))
