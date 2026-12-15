// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict'
import {readFileSync, writeFileSync} from 'node:fs'
import {join} from 'node:path'

const file = name => join(process.env.RUN_DIR, name)
const read = name => JSON.parse(readFileSync(file(name + '.json'), 'utf8'))
const observed = readFileSync(file('reads.jsonl'), 'utf8').trim().split('\n').map(line => JSON.parse(line))
const selection = step => observed.filter(r => r.step === step)
const groups = read('mixed-groups')
const chain = read('mixed').mixed
assert.equal(observed.length, 16)
const counts = {}
for (const row of observed) {
  const standard = row.profile.kind === 'secp-sighash'
  const name = standard ? 'standard' : 'legacy'
  assert.equal(row.controls, 12)
  assert.equal(row.verifier, standard
    ? '0x709f3fda12f561cfacf92273c57a98fede188a3f1a59b1f888d113f9cce08649'
    : '0x9017dadb5493e6317da3bab8a1456851d45043ff701d6455a03abdabcad99e3e')
  assert.equal(row.calls.filter(c => c.call === 2091).length, standard ? 0 : 1)
  assert.equal(row.updates.at(-1).frame, standard ? 'u64-le' : 'u32-le')
  const tally = counts[name] ??= { groups: 0, refused: 0, calls: 0, updates: 0, controls: 0 }
  tally.groups++
  tally.refused += Number(row.exit !== 0)
  tally.calls += row.calls.length
  tally.updates += row.updates.length
  tally.controls += row.controls
}

for (const step of ['mint', 'burn', 'reversed']) {
  const rows = selection(step === 'reversed' ? 'shared input collision' : step)
  const approved = read(step + '-coverage')
  assert.equal(rows.length, step === 'mint' ? 1 : 2)
  assert.equal(rows.length, approved.length)
  for (const [i, {owner, trace, digest}] of approved.entries()) {
    const row = rows[i]
    assert.equal(row.exit, 0)
    assert.equal(row.packed, trace.packed_hash)
    assert.equal(row.descriptor, trace.descriptor)
    assert.equal(row.digest, '0x' + digest)
    assert.equal(row.owner, '0x' + trace.coverage.lock_hash)
    assert.deepEqual(row.group, trace.coverage.group_inputs)
    assert.deepEqual(row.profile, trace.coverage.profile)
    assert.deepEqual(row.updates, trace.coverage.updates)
    if (step !== 'reversed') {
      const measured = groups.steps.find(r => r.step === step)
      const lock = owner === 'legacy' ? measured.old_lock : measured.standard_lock
      assert.equal(row.transaction, measured.tx_hash)
      assert.equal(row.cycles, lock.cycles)
      assert.equal('0x' + row.lock, lock.elf_sha256)
    }
  }
}
for (const { result } of chain.rejected) {
  const records = selection(result.label)
  assert(records.length > 0)
  for (const row of records) {
    const here = 'Inputs[' + row.group[0] + '].Lock'
    assert.equal(row.exit, result.expected.source === here ? result.expected.error_code : 0)
  }
}

const [wallet, raw] = selection('burn')
assert.equal(wallet.packed, raw.packed)
assert.notEqual(wallet.digest, raw.digest)
assert.equal(wallet.updates.at(-1).payload_hash, raw.updates.at(-1).payload_hash)
assert.equal(wallet.updates.at(-1).bytes, 44)
assert.equal(raw.updates.at(-1).bytes, 44)
assert.equal(selection('standard only').length, 1)
assert.equal(selection('standard only')[0].exit, 0)
const [table, sameRaw] = selection('stale standard seal')
assert.notEqual(table.digest, wallet.digest)
assert.equal(sameRaw.digest, raw.digest)
for (const [name, codes] of [['stale raw seal', [0, 5]], ['standard seal only', [-31, 0]]]) {
  const candidates = selection(name)
  assert.deepEqual(candidates.map(r => r.exit), codes)
  for (const [i, before] of [wallet,raw].entries()) {
    const after = candidates[i]
    assert.equal(before.transaction, after.transaction)
    assert.notEqual(before.packed, after.packed)
    assert.equal(before.digest, after.digest)
    assert.deepEqual(before.updates, after.updates)
  }
}
assert.equal(counts.legacy.groups, 9)
assert.equal(counts.standard.groups, 7)
assert.equal(counts.legacy.refused, 2)
assert.equal(counts.standard.refused, 2)
const summary = JSON.stringify(counts, null, 2) + '\n'
writeFileSync(file('summary.json'), summary)
process.stdout.write(summary)
