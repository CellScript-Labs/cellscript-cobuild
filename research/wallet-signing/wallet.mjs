// SPDX-License-Identifier: MIT
// One process per dispatch. Only the original public proposal and accepted
// public proofs are available. No signer keys or saved SDK state are loaded.
import assert from 'node:assert/strict'
import {existsSync, readFileSync, writeFileSync} from 'node:fs'
import {join} from 'node:path'
import {pathToFileURL} from 'node:url'
import {spawnSync} from 'node:child_process'

const row = JSON.parse(readFileSync(0, 'utf8'))
const {mode, wallet, widths, expected} = row
assert(['compiled-source', 'independent'].includes(mode))
const directory = mode === 'independent' ? 'architect-sdk' : 'developer-sdk'
const sdk = await import(pathToFileURL(join(process.env.RUN_DIR, 'bundle', directory, 'src/index.ts')))
const genesisHash = '0xb1308c5915db1ae2ed1511f83daf95224bbdef11e226d7054b5720b9efee90d5'
const verifier = '0x1f55dc1cee96cfee4022a0ce9a6808c4d6056c460625b6f009a529d3c872f1f3'
const secp = '0x709f3fda12f561cfacf92273c57a98fede188a3f1a59b1f888d113f9cce08649'
assert.equal(wallet.code_hash, secp)
assert.equal(wallet.hash_type, 'data')
assert.match(wallet.args, /^0x[0-9a-f]{40}$/)
const bytes = s => {
  assert.match(s, /^0x(?:[0-9a-f]{2})*$/)
  return Buffer.from(s.slice(2), 'hex')
}
const hex = b => '0x' + Buffer.from(b).toString('hex')
const hash = b => hex(sdk.reviewSigningMessage(b, {
  mode: {kind:'blake2b256', personalization:[...Buffer.from('ckb-default-hash')]},
  parts:[{frame:'raw',span:{offset:0,length:b.length}}],prefix:[],suffix:[]
}).message.digest)
const spent = Object.fromEntries(Object.entries(row.spent).map(([k,v]) => [k,bytes(v)]))
const lock = spent.output.subarray(spent.output.readUInt32LE(8), spent.output.readUInt32LE(12))
assert.equal(lock.length, 73)
assert.equal(hex(lock.subarray(16,48)), secp)
assert.equal(lock[48], 0)
assert.equal(hex(lock.subarray(53)), wallet.args)
const settings = {widths,walletLockHash:hash(lock)}
const deployment = {chainId:'ckb_integration_test',genesisHash,typeHash:row.policy,rotation:{from:0,to:7}}
function decode(data) {
  const b = Buffer.from(data)
  assert.equal(b.length, 88)
  assert.equal(b.readBigUInt64LE(), 1n)
  const mask = b.readBigUInt64LE(16)
  assert(mask > 0n && mask <= 3n)
  const members = []
  for (const [i,algorithm] of [0,7].entries()) {
    const key = b.subarray(24+i*32,56+i*32)
    assert(key.subarray(20).every(v => v === 0))
    assert.equal(key.some(Boolean), Boolean(mask & (1n << BigInt(i))))
    if (key.some(Boolean)) members.push({algorithm,key:hex(key),verifier,
      encoding:algorithm === 0 ? {kind:'u32-le',minimum:41,maximum:104} : {kind:'fixed',bytes:96}})
  }
  return {revision:b.readBigUInt64LE(8),members}
}
function verify(request, proof) {
  let profile, owner
  if (request.stage === 'wallet') {
    assert.equal(request.walletLockHash,settings.walletLockHash)
    profile = 'wallet'
    owner = wallet.args.slice(2)
  } else {
    assert.equal(request.member.verifier,verifier)
    assert.deepEqual(request.member,row.members[request.writer])
    assert([0,7].includes(request.member.algorithm))
    profile = request.member.algorithm === 0 ? 'der' : 'bip340'
    owner = request.member.key.slice(2,42)
  }
  const result = spawnSync(process.env.CPC_VERIFY, [profile,owner,request.digest.slice(2),hex(proof).slice(2)])
  if (result.error) throw result.error
  assert([0,1].includes(result.status))
  return result.status === 0
}

const packed = bytes(row.unsigned)
const resume = responses => sdk.prepareCpcSigning(packed,spent,deployment,decode,settings,
  JSON.parse(JSON.stringify(responses)),verify)
const start = resume([])
assert.equal(start.review.mode,mode)
assert.equal(start.review.context,row.context)
assert.deepEqual(start.review.members,row.members)
// Persist the actual request before dispatch. A later process must submit
// the original ID even if it can reconstruct an identical signing digest.
const journal = lane => join(process.env.RUN_DIR, 'requests-' + [mode,row.step,lane].join('-') + '.json')
const file = journal(row.lane)
const issued = existsSync(file) ? JSON.parse(readFileSync(file)) : []
const transferred = row.lane === 'extended'
const imports = transferred ? JSON.parse(readFileSync(journal('partial'))) : []
if (transferred) {
  // The Rust extension plan has checked the single permitted reservation
  // change. Only writers 0..2 are transferred under that explicit decision.
  assert.equal(row.step,'rotate')
  assert.deepEqual(widths,[108,96,108,96])
  assert.equal(imports.length,4)
  for (let i=0;i<4;i++) {
    const old = imports[i], next = start.pending[i]
    assert.notEqual(old.id,next.id)
    assert.deepEqual({...old,id:next.id},next)
  }
}
const member = row.responses.filter(r => r.writer < widths.length).map(r => {
  if (transferred && r.writer < 3) {
    assert.throws(() => resume([{...r,request:imports[r.writer].id}]),/stale request/)
    return {...r,request:start.pending[r.writer].id}
  }
  return {...r,request:issued[r.writer].id}
})
let stage = resume(member)
const approvals = row.responses.filter(r => r.writer === widths.length)
assert.equal(approvals.length, expected ? 0 : 1)
if (expected) {
  const current = stage.pending.find(p => p.writer === expected.writer)
  assert(current)
  assert.equal(current.digest,expected.digest)
  assert.equal(current.descriptor,expected.descriptor)
  assert.equal(current.stage,expected.writer === widths.length ? 'wallet' : 'policy')
  if (current.stage === 'policy') assert.deepEqual(current.member,row.members[current.writer])
  assert.equal(stage.packed,undefined)
  assert.equal(issued[expected.writer],undefined)
  issued[expected.writer] = current
  writeFileSync(file,JSON.stringify(issued),{mode:0o600})
} else {
  assert.equal(stage.stage,'wallet')
  assert.deepEqual(stage.pending[0],issued[widths.length])
  const all = [...member,{...approvals[0],request:issued[widths.length].id}]
  stage = resume(all)
  assert.equal(stage.stage,'assembled')
  assert.equal(hex(stage.packed),row.final)
  assert.deepEqual(resume([...member.reverse(),all.at(-1)]),stage)
  for (const [index,entry] of all.entries()) {
    const changed = bytes(entry.proof)
    changed[changed.length-1] ^= 1
    assert.throws(() => resume(all.with(index,{...entry,proof:hex(changed)})),/proof rejected/)
  }
}
process.stdout.write(JSON.stringify({stage:stage.stage, prior:row.responses.length,
  pending:stage.pending.map(p=>p.writer), context:stage.review.context,
  requestId:expected ? issued[expected.writer].id : null,
  digest:expected?.digest ?? null, packed:expected ? null : hash(stage.packed)}))
