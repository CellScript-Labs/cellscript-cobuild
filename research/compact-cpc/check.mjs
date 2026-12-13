// SPDX-License-Identifier: MIT
import {strict as assert} from 'node:assert'
import {readFileSync} from 'node:fs'
const pairs = JSON.parse(readFileSync('comparison.json','utf8'))
assert.deepEqual(pairs.map(x=>x.tag),[0x31,0x52])
const names = ['initialize','migrate','hybrid','rotate','exercise']
const packed = new Set()
for (const pair of pairs) {
  for (const rows of [pair.before,pair.after]) {
    assert.deepEqual(rows.map(x=>x.name),names)
    for (const [i,tx] of rows.entries()) {
      const [wallet,policy] = tx.groups
      assert.equal(policy.images.length,1+[1,2,2,4,2][i])
      assert.equal(wallet.cycles+policy.cycles, tx.cycles)
      assert.deepEqual(tx.controls.map(c=>c.exit),[47,48])
      for (const g of tx.groups) {
        const cost = g.images.reduce((s,v)=>s+v.instruction_cycles+v.synchronous_syscall_cycles,0)
        assert.equal(cost+g.scheduler_and_loading_cycles,g.cycles)
      }
    }
  }
  for (const [i,b] of pair.before.entries()) {
    const a = pair.after[i]
    for (const key of ['packed','bytes','digest','controls']) assert.deepEqual(a[key],b[key])
    packed.add(a.packed)
    assert.deepEqual(a.groups[0],b.groups[0])
    const [old,now]=[b.groups[1],a.groups[1]]
    assert.equal(now.script,old.script)
    assert.deepEqual(now.images.slice(1),old.images.slice(1))
    const [x,y]=[old.images[0],now.images[0]]
    for (const metric of ['instructions','instruction_cycles','elf_bytes']) assert.ok(y[metric]<x[metric])
    for (const metric of ['stack_bytes','touched_guest_bytes']) assert.ok(y[metric]<=x[metric])
    assert.ok(a.cycles<b.cycles)
  }
}
assert.equal(packed.size,10)
console.log('Ten matched operations, twenty matched refusal controls and unchanged wallet and child execution.')
