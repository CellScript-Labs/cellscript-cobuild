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
if (row.resize) {
  assert.equal(row.step,'rotate')
  assert.equal(row.lane,'partial')
  assert.deepEqual(widths,[108,96,108,1])
  const {plan, widths:next, unsigned} = row.resize
  assert.deepEqual(next,[108,96,108,96])
  const responses = row.responses.map(r => ({...r, request:issued[r.writer].id}))
  assert.equal(responses.length,4)
  const source = {packed,spent,deployment,decode,layout:settings,responses,verify}
  const review = sdk.previewCpcResize(source,next)
  assert.equal(review.priorStage,'wallet')
  assert.equal(review.context,start.review.context)
  assert.equal(review.mode,mode)
  assert.equal(review.priorCandidate,plan.prior_candidate)
  assert.equal(review.proposed,plan.next_unsigned)
  assert.equal(review.maximalCandidate,plan.proposed_candidate)
  assert.equal(review.proposed,hash(bytes(unsigned)))
  assert.equal(review.wallet.proof,null)
  assert.equal(review.wallet.status,'waiting-for-predecessors')
  assert.equal(plan.writers[4].status,'unsigned')
  assert.deepEqual(plan.writers[4].predecessors,[0,1,2,3])
  for (const [i,w] of review.writers.entries()) {
    const other = plan.writers[i]
    assert.equal(w.status,other.status)
    assert.equal(w.writer,other.writer)
    assert.equal(w.member.key,hex(other.owner))
    assert.equal(w.member.verifier,hex(other.verifier))
    assert.deepEqual(w.after,{offset:other.seal.offset,length:other.seal.placeholder})
    assert.equal(w.before.offset,start.review.ranges[i].offset)
    assert.equal(w.before.length,widths[i])
  }
  const apply = (permit,checked=JSON.parse(JSON.stringify(review))) =>
    sdk.resizeCpcSigning(source,next,checked,permit)
  const altered = structuredClone(review)
  altered.writers[3].status = 'eligible'
  assert.throws(()=>apply(()=>assert.fail('stale review reached permit'),altered),/stale reservation review/)
  for (const bad of [[3],[0,1,2,4]]) assert.throws(()=>apply(()=>bad),/ineligible/)
  const denied = apply(()=>[])
  assert.deepEqual(denied.responses,[])
  assert.equal(denied.importedCandidate,review.proposed)
  const result = apply(checked => {
    assert.deepEqual(checked,review)
    return [0,1,2]
  })
  assert.equal(hex(result.packed),unsigned)
  assert.deepEqual(result.responses.map(r=>r.writer),[0,1,2])
  assert.equal(result.importedCandidate,plan.proposed_candidate)
  assert.deepEqual(result.state.pending.map(p=>p.writer),[3])
  writeFileSync(journal('imports'),JSON.stringify(result.responses),{mode:0o600,flag:'wx'})
  process.stdout.write(JSON.stringify(review))
} else {
  const imports = row.lane === 'extended' ? JSON.parse(readFileSync(journal('imports'))) : []
  const member = row.responses.filter(r => r.writer < widths.length).map(r => {
    if (row.lane === 'extended' && r.writer < 3) {
      const previous = JSON.parse(readFileSync(journal('partial')))[r.writer]
      assert.throws(() => resume([{...r,request:previous.id}]),/stale request/)
      const retained = imports[r.writer]
      assert.equal(retained.proof,r.proof)
      assert.equal(retained.writer,r.writer)
      return retained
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
}
