// SPDX-License-Identifier: MIT
import {execFileSync} from 'node:child_process'
import assert from 'node:assert/strict'
import {createHash} from 'node:crypto'
import {readFileSync} from 'node:fs'
import {fileURLToPath} from 'node:url'

const read = path => JSON.parse(readFileSync(path))
const hash = bytes => createHash('sha256').update(bytes).digest('hex')
process.chdir(fileURLToPath(new URL('.', import.meta.url)))
const baseline = readFileSync('../mixed-bundle/translation.rev', 'utf8').trim()
const archived = path => execFileSync('git', ['show', baseline + ':' + path])
const {entry, corpus, source, results, inventory} = read('measurements.json')
assert.equal(entry, 'message')
assert.equal(corpus, 'messages')
assert.equal(hash(archived('src/' + entry + '.cell')), source)
const {before, after, control, candidate} = results
assert.equal(before.sha256, '942cedc971a41537eaff66001eb4cc5e6ed62a60ad48c1f9ede0b267a8e2d694')
assert.equal(after.sha256, control.sha256)
assert.deepEqual(after.frames, control.frames)
assert(!before.frames.some(([name]) => name === 'classify'))
assert(after.frames.some(([name]) => name === 'classify'))
assert.equal(new Set(Object.values(results).map(item => item.facts)).size, 1)
assert.equal(control.plan, candidate.plan)
assert.equal(control.proofs, candidate.proofs)
assert.deepEqual(control.frames.map(([name,, blocks]) => [name, blocks]), candidate.frames.map(([name,, blocks]) => [name, blocks]))
for (const [i, [, bytes]] of control.frames.entries()) {
  assert([1040, 1168].includes(bytes - candidate.frames[i][1]))
}

function costs(groups) {
  return {
    groups: groups.length,
    cycles: groups.reduce((total, row) => total + row.group_cycles, 0),
    stack: Math.max(...groups.map(row => row.stack_bytes)),
    touched: Math.max(...groups.map(row => row.touched_bytes))
  }
}

const rows = ['../../docs/', '../../docs/development-040/', './'].map(prefix => prefix === '../../docs/' ? JSON.parse(archived('docs/' + corpus + '.json')) : read(prefix + corpus + '.json'))
for (const [i, set] of rows.entries()) {
  assert.equal(set.length, 25)
  const elf = [before, control, candidate][i]
  const primary = set.map(row => row.cellscript)
  const secondary = set.filter(row => row.claim_type).map(row => row.claim_type.cellscript)
  assert.equal(secondary.length, 0)
  function check(g, reference, previous) {
    assert.equal(g.elf_bytes, elf.bytes)
    assert.equal(g.elf_sha256, elf.sha256)
    assert.equal(g.code_cell_shannons, (elf.bytes + 61) * 100_000_000)
    assert.equal(g.exit, reference.exit)
    assert.equal(g.tx_bytes, reference.tx_bytes)
    if (i === 2) {
      for (const k of ['group_cycles','stack_bytes','touched_bytes','elf_bytes']) assert(g[k] <= previous[k], k)
    }
  }
  for (const [j, row] of set.entries()) {
    const {cellscript, claim_type: claim, ...rest} = row
    const {cellscript: previous, claim_type: old, ...original} = rows[1][j]
    assert.deepEqual(rest, original)
    check(cellscript, row.upstream, previous)
    if (claim) {
      assert.deepEqual(claim.upstream, old.upstream)
      check(claim.cellscript, claim.upstream, old.cellscript)
    } else assert.equal(claim, old)
  }
  assert.deepEqual(inventory[i], {
    label: ['public','control','candidate'][i], elf: elf.bytes, sha256: elf.sha256,
    all: costs(primary), accept: costs(primary.filter(g => !g.exit)), reject: costs(primary.filter(g => g.exit)),
    secondary: secondary.length ? costs(secondary) : null
  })
}
assert(inventory[2].all.stack < inventory[0].all.stack)
assert(inventory[2].all.cycles < inventory[0].all.cycles)

// The optional live mode also binds the compiler's independently checked files.
if (process.argv.length > 2) {
  const [arm, file] = process.argv.slice(2)
  const meta = read(file + '.meta.json')
  const lowering = read(file + '.lowering.json')
  const bytes = readFileSync(file)
  assert.deepEqual(results[arm], {
    sha256: hash(bytes), bytes: bytes.length,
    frames: lowering.entries.filter(e => !e.name.startsWith('_')).map(e => [e.name, e.frame_size_bytes, e.typed_blocks.length]),
    facts: hash(JSON.stringify(meta.actions[0].effects)),
    proofs: meta.runtime.proof_plan.length, plan: hash(JSON.stringify(meta.runtime.proof_plan))
  })
}
console.log('Co-Build message Type · 25 primary groups, 0 secondary groups · records agree')
