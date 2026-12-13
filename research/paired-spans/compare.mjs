// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {join} from 'node:path'
const read = (name) => JSON.parse(readFileSync(join(process.argv[2], name + '.json'), 'utf8'))
const [expanded, before, paired] = ['expanded', 'before', 'paired'].map(read)
const historical = JSON.parse(readFileSync(new URL('../signing-transcript/optimized.json', import.meta.url)))
for (const rows of [expanded, before, paired, historical]) {
  assert.equal(rows.length, 152)
  assert.equal(rows.filter(x => x.control).length, 54)
}
const semantic = ({bytes,control,descriptor,digest,domain,domain_bytes}) =>
  ({bytes,control,descriptor,digest,domain,domain_bytes})
let fixed = 0
const costs = new Map()
for (const [i,row] of paired.entries()) {
  const prior = before[i], explicit = expanded[i]
  for (const other of [explicit, prior, historical[i]]) assert.deepEqual(semantic(other), semantic(row))
  assert.equal(row.source_sha256, prior.source_sha256)
  assert.equal(row.personalized.sha256,row.elf_sha256)
  const cost = a => [a.elf,a.personalized.cycles,a.personalized.instructions,a.personalized.stack,a.personalized.pages_bytes]
  const delta = a => cost(row).map((n,j) => n-cost(a)[j])
  assert.deepEqual(delta(prior),[0,-2,0,0,0])
  assert.deepEqual(row.personalized.syscalls,explicit.personalized.syscalls)
  assert.equal(row.fixture_cycles,prior.fixture_cycles-2)
  if (row.domain === 'ckb-default-hash') {
    assert.deepEqual(row.personalized,row.ordinary)
    assert.equal(row.fixture_cycles,row.ordinary_fixture_cycles)
    assert.equal(row.elf,row.ordinary_elf)
    assert.deepEqual(row,{...explicit,source_sha256:row.source_sha256})
    fixed++
  } else {
    assert.ok(delta(explicit).every(n => n <= 0))
  }
  const key = JSON.stringify(delta(explicit))
  costs.set(key,(costs.get(key) ?? 0)+1)
}
assert.equal(fixed,62)
console.log('Exact digest and descriptor parity for all 152 cases. Matched 62 fixed-domain ELFs.')
console.log('ELF bytes, group cycles, instructions, stack bytes, touched bytes vs explicit vectors', Object.fromEntries(costs))
