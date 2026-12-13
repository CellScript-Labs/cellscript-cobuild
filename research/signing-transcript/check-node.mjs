// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { pathToFileURL } from 'node:url'
import { resolve } from 'node:path'

const read = path => JSON.parse(readFileSync(path, 'utf8'))
const sdk = 'target/policy/sdk'
const { packedTranscriptDigest, signingTranscripts } = await import(pathToFileURL(resolve(sdk, 'src/index.ts')))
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
  const input = {
    personalization: Buffer.from('cs-extra-demo-v1'),
    prefix: new Uint8Array(),
    spans: [{offset:bytes.length-8193,length:8193}],
    suffix: new Uint8Array()
  }
  const actions = row.step === 'rotate' ? ['mint','burn'] : [row.step]
  for (const action of actions) {
    assert.ok(row.groups[action])
    const index = signingTranscripts.findIndex(s => s.entry === 'action:' + action)
    const digest = () => '0x' + Buffer.from(packedTranscriptDigest(index, bytes, input)).toString('hex')
    assert.equal(digest(), row.material_digest)
    bytes[bytes.length-1] ^= 1
    assert.notEqual(digest(), row.material_digest)
    bytes[bytes.length-1] ^= 1
  }
}
