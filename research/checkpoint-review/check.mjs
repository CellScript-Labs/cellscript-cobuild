// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {join} from 'node:path'
import {pathToFileURL} from 'node:url'
const dir = process.argv[2]
const load = key => JSON.parse(readFileSync(join(dir,key+'.json')))
const records = load('private-checkpoints')
const stages = load('checkpoints')
const preflight = load('preflight')
const signed = load('signed')
const extensions = load('extension')
const same = (a,b) => a.mode===b.mode && a.step===b.step && a.lane===b.lane
assert.equal(records.length,stages.length)
assert.equal(stages.length,preflight.filter(p=>['compact','full'].includes(p.lane)).length + 4)
assert.equal(new Set(stages.map(s=>[s.mode,s.step,s.lane,s.order.length].join('/'))).size,stages.length)
let total = 0
for (const [i,s] of stages.entries()) {
  const {record,commitment,packed,requests,seals} = records[i]
  const rec = JSON.parse(record)
  const sdk = {'compiled-source':'developer-sdk',independent:'architect-sdk'}[s.mode]
  const {reviewSigningMessage} = await import(pathToFileURL(join(dir,'bundle',sdk,'src/index.ts')))
  const hash = bytes => Buffer.from(reviewSigningMessage(bytes, {
    mode:{kind:'blake2b256',personalization:[...Buffer.from('ckb-default-hash')]},
    prefix:[],suffix:[],parts:[{frame:'raw',span:{offset:0,length:bytes.length}}]
  }).message.digest).toString('hex')
  const domain = (name,text) => hash(Buffer.concat([Buffer.from(name),Buffer.from([0]),Buffer.from(text)]))
  assert.equal(rec.profile,'cellscript-signing-checkpoint-v1')
  assert.equal(domain(rec.profile,record),commitment)
  assert.equal(JSON.stringify(rec),record)
  assert.equal('0x'+hash(Buffer.from(packed,'hex')),s.candidate)
  assert.equal(rec.candidate,s.candidate)
  assert.equal(requests.length,s.order.length)
  assert.equal(seals.length,s.order.length)
  assert.deepEqual(rec.approvals,requests.map((text,j)=>{
    const req = JSON.parse(text)
    assert.equal(req.session,rec.session)
    assert.equal(req.writer,s.order[j])
    total++
    return {request:domain('cellscript-checkpoint-request-v1',text),seal:seals[j],writer:req.writer}
  }))
  const count = preflight.filter(p=>same({...s,lane:'full'},p)).length
  const wallet = count - 1
  const n = s.order.length
  assert.ok(n>0 && n<=count)
  const complete = n===count
  const indices = Array.from({length:Math.min(n,wallet)},(_,j)=>j)
  assert.deepEqual(s.order,complete?[...indices.reverse(),wallet]:indices)
  assert.equal(s.stage,complete?'awaiting-final-verification':'partially-authorized')
  assert.deepEqual(s.writers,Array.from({length:count},(_,j)=>
    j<n?'accepted':j===wallet && n<wallet?'waiting':'ready'))
  if (s.lane==='partial'||s.lane==='extended') {
    const plan = extensions.find(p=>p.mode===s.mode)
    assert.equal(s.step,'rotate')
    assert.equal(n,s.lane==='partial'?4:3)
    assert.equal(s.candidate,s.lane==='partial'?plan.prior:plan.proposed)
  } else if (complete) {
    assert.equal(s.candidate,signed.find(p=>same(s,p)).execution.transaction)
  } else {
    assert.equal(s.candidate,preflight.find(p=>same(s,p)&&p.writer===n).candidate)
  }
}
console.log('SDK checked',records.length,'checkpoints and',total,'ordered approvals')
