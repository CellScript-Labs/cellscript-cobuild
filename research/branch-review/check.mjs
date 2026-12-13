// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {join} from 'node:path'
const [dir, reference, pin] = process.argv.slice(2)
const load = name => JSON.parse(readFileSync(join(dir, name + '.json')))
const old = JSON.parse(readFileSync(reference))
const receipt = load('receipt')
assert.equal(receipt.compiler, readFileSync(pin,'utf8').trim())
assert.notEqual(receipt.elf, old.elf)
assert.equal(receipt.verifier, old.verifier)
const manifest = new Map(readFileSync(new URL('guests.sha256',import.meta.url),'utf8').trim().split('\n').map(line => {
  const [sha,name] = line.split(/\s+/)
  return [name,sha]
}))
for (const name of ['initialize','migrate','hybrid','rotate','exercise']) {
  const [control] = old[name].groups[1].images
  const [branch] = receipt[name].groups[1].images
  for (const pin of ['old','new']) {
    assert.equal(control.sha256,manifest.get(pin+'-control-independent.elf'))
    assert.equal(branch.sha256,manifest.get(pin+'-branch-independent.elf'))
  }
}
const rows = load('execution')
const requests = load('preflight')
const signed = load('signed')
const observed = load('observed')
const locations = new Map()
const digests = new Map()
const descriptors = new Set()
let before = 0, after = 0, blank = 0
for (const row of rows) {
  const final = row.writer === null
  const ref = final ? signed[after++] : requests[before++]
  assert.equal(row.mode, ref.mode)
  assert.equal(row.step, ref.step)
  assert.equal(row.rejected, final ? 'absent-trace' : 'wrong-site')
  assert.equal(row.exit, final ? 0 : ref.exit)
  assert.equal(row.transaction, final ? ref.execution.transaction : ref.probe)
  assert.equal(row.digest, final ? ref.execution.call.digest : ref.digest)
  if (!final) assert.equal(row.writer, ref.writer)
  const call = observed[row.step].call
  const extra = Buffer.from(receipt[row.step].tx.witnesses[1].slice(2), 'hex')
  // Before writer zero all remaining proof bytes have been cleared.
  // Later writers retain the first signer's key in this policy.
  const site = row.writer === 0 ? 0 : Number(extra.readUInt32LE(24) !== 0)
  if (row.writer === 0) blank++
  assert.equal(row.site, site)
  assert.equal(row.entry, call.entry)
  assert.equal(row.digest, call.digest)
  if (final) assert.equal(row.resume, call.return)
  if (locations.has(site)) assert.equal(row.resume, locations.get(site))
  locations.set(site, row.resume)
  if (!digests.has(row.step)) digests.set(row.step,new Map())
  digests.get(row.step).set(site,row.digest)
  assert.match(row.descriptor,/^[0-9a-f]{64}$/)
  descriptors.add(row.descriptor)
}
assert.equal(before, 76)
assert.equal(after, 22)
assert.equal(blank, 22)
assert.equal(locations.size, 2)
assert.notEqual(locations.get(0),locations.get(1))
assert.equal(descriptors.size, 1)
assert.equal(digests.size, 5)
// A Schnorr public key can contain a zero word. At least initialization
// and rotation begin with a framed compressed ECDSA public key.
for (const name of ['initialize','migrate','rotate','exercise']) {
  const sites = digests.get(name)
  assert.equal(sites.size,2)
  assert.equal(sites.get(0),sites.get(1))
}
console.log('Checked 98 calls, 76 wrong-site controls and 22 missing-trace controls.')
