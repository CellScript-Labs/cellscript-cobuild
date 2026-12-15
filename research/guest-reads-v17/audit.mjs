// SPDX-License-Identifier: MIT
// Reconcile successful and failed groups with the independent descriptor and signed proposals.
import assert from 'node:assert/strict'
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
const file = name => join(process.env.RUN_DIR, name)
const read = name => readFileSync(file(name), 'utf8')
const rows = name => read(name + '.jsonl').trim().split('\n').map(line => JSON.parse(line))
const report = JSON.parse(read('signed.json'))
const reads = rows('reads')
const coverage = rows('coverage')
assert.equal(reads.length, 70)
assert.equal(coverage.length, 20)
const summary = {}
for (const [n, key] of ['original', 'cellscript'].entries()) {
  const arm = report[key]
  const groups = reads.slice(n * 35, n * 35 + 35)
  const signed = groups.slice(0, 10)
  for (const [i, row] of signed.entries()) {
    const signer = coverage[n * 10 + i]
    for (const k of ['group', 'step', 'transaction', 'packed', 'digest', 'descriptor', 'profile']) {
      assert.deepEqual(row[k], signer[k], k)
    }
    assert.equal(row.updates.length, signer.updates)
    assert.equal(row.exit, 0)
  }
  const [prefix, retained, suffix] = signed.slice(-3)
  assert.equal(prefix.digest, retained.digest)
  assert.notEqual(prefix.packed, retained.packed)
  assert.notEqual(prefix.descriptor, retained.descriptor)
  assert.deepEqual(prefix.updates, retained.updates)
  assert.equal(suffix.packed, retained.packed)
  assert.notEqual(suffix.digest, retained.digest)
  assert.notEqual(suffix.owner, retained.owner)
  const selection = step => groups.filter(row => row.step === step)
  for (const name of ['resigned_message', 'resigned_extra']) {
    const fresh = selection(name)
    assert.deepEqual(fresh.map(row => row.exit), [0, 0])
    assert.equal(fresh[0].transaction, signed[0].transaction)
    assert.notEqual(fresh[0].digest, signed[0].digest)
    assert.equal(fresh[0].digest, fresh[1].digest)
  }
  for (const { result } of arm.rejected) {
    const calls = selection(result.label)
    assert(calls.length > 0)
    assert.equal(new Set(calls.map(row => row.packed)).size, 1)
    for (const row of calls) {
      const target = 'Inputs[' + row.group[0] + '].Lock'
      assert.equal(row.exit, result.expected.source === target ? result.expected.error_code : 0)
    }
  }
  // An OTX change outside this order is scanned but must not change this owner's digest.
  for (const [i, label] of ['first OTX output', 'second OTX output'].entries()) {
    const rejected = selection(label)
    assert.equal(rejected.length, 2)
    for (const [j, base] of [retained, suffix].entries()) {
      const row = rejected[j]
      assert.equal(row.owner, base.owner)
      assert.equal(row.digest === base.digest, i !== j)
      assert.equal(row.exit, i === j ? 5 : 0)
    }
  }
  for (const row of groups) {
    assert.equal(row.controls, 12)
    assert(row.cycles > 0)
    assert.equal(row.verifier, '0x9017dadb5493e6317da3bab8a1456851d45043ff701d6455a03abdabcad99e3e')
    const loaded = row.calls.filter(c => c.call === 2091)
    assert.equal(loaded.length, 1)
    assert.deepEqual([loaded[0].source, loaded[0].index, loaded[0].status, loaded[0].bytes], ['0x3', 0, 0, 137840])
    assert.equal(row.calls.filter(c => c.status !== 0).every(c => c.call === 2074 && c.status === 1 && c.bytes === 0), true)
  }
  const counts = {}
  for (const row of groups) {
    const domain = Buffer.from(row.profile.personalization).toString('ascii')
    const entry = counts[domain] ??= { groups: 0, refused: 0, calls: 0, updates: 0, controls: 0 }
    entry.groups++
    entry.refused += Number(row.exit !== 0)
    entry.calls += row.calls.length
    entry.updates += row.updates.length
    entry.controls += row.controls
  }
  assert.deepEqual(Object.values(counts).map(x => [x.groups, x.refused]), [[24, 4], [4, 1], [7, 2]])
  summary[key] = counts
}
assert.deepEqual(summary.original, summary.cellscript)
const output = JSON.stringify(summary, null, 2) + '\n'
writeFileSync(file('summary.json'), output)
process.stdout.write(output)
