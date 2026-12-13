// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { pathToFileURL } from 'node:url'
import { resolve } from 'node:path'

const read = path => JSON.parse(readFileSync(path, 'utf8'))
const sdk = 'target/policy/sdk'
const { reviewSigningSite, signingTranscripts } = await import(pathToFileURL(resolve(sdk, 'src/index.ts')))
const expected = read('research/mixed-bundle/policy/identities.json').current
const metadata = read('target/policy/build/main.elf.meta.json')
assert.deepEqual(signingTranscripts, expected.signing_transcripts)
assert.deepEqual(metadata.runtime.signing_transcripts, signingTranscripts)
assert.deepEqual(read(sdk + '/cellscript-builder-manifest.json').signing_transcripts, signingTranscripts)
assert.equal(metadata.runtime.proof_plan_soundness.status, 'passed')
assert.equal(metadata.runtime.proof_plan.filter(p => p.category === 'transaction-transcript' && p.status === 'checked-runtime').length,2)
const root = process.argv[2]
const rows = read(root + '/groups.json')
assert.deepEqual(rows.map(r => r.step), ['mint','rotate','burn'])
for (const row of rows) {
  const bytes = readFileSync(root + '/' + row.step + '.packed')
  assert.equal(bytes.length, row.tx_bytes)
  assert.equal(bytes.readUInt32LE(0), bytes.length)
  assert.deepEqual(row.witness_lengths, [row.step === 'rotate' ? 255 : 178, 8193])
  const start = bytes.length - 8193
  const input = {
    mode: {kind: 'blake2b256', personalization: [...Buffer.from('cs-extra-demo-v1')]},
    prefix: [], suffix: [],
    parts: [
      {frame: 'u32-le', span: {offset: start, length: 128}},
      {frame: 'u64-le', span: {offset: start + 128, length: 0}},
      {frame: 'u64-le', span: {offset: start + 128, length: 8065}}
    ]
  }
  const actions = row.step === 'rotate' ? ['mint','burn'] : [row.step]
  for (const action of actions) {
    assert.ok(row.groups[action])
    const index = signingTranscripts.findIndex(s => s.entry === 'action:' + action)
    assert.ok(index >= 0)
    const digest = () => {
      const {message} = reviewSigningSite(index, bytes, input)
      assert.equal(message.kind, 'blake2b256')
      return '0x' + Buffer.from(message.digest).toString('hex')
    }
    assert.equal(digest(), row.material_digest)
    for (const at of [start, start + 128, bytes.length - 1]) {
      bytes[at] ^= 1
      assert.notEqual(digest(), row.material_digest)
      bytes[at] ^= 1
    }
    const [a,b,c] = input.parts
    for (const i of [0,1,2]) {
      const changed = structuredClone(input)
      changed.parts[i].span.offset--
      assert.throws(() => reviewSigningSite(index, bytes, changed), /typed hash operation/)
    }
    for (const parts of [[a,c], [a,{...b,frame:'raw'},c], [a,{...b,frame:'u32-le'},c], [c,b,a]]) {
      assert.throws(() => reviewSigningSite(index, bytes, {...input, parts}))
    }
  }
}
const manifest = read(sdk + '/cellscript-builder-manifest.json')
assert.deepEqual(manifest.policy_artifact, expected.policy)
for (const [key, value] of Object.entries(expected.identity)) assert.equal(manifest[key], value)
