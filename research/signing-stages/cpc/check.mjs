// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { encodeEntryWitness, packedTranscriptDigest, reviewPackedTranscript, signingTranscripts } from './src/index.ts'

const load = file => JSON.parse(readFileSync(file, 'utf8'))
assert.equal(signingTranscripts.length, 1)
assert.equal(signingTranscripts[0].entry, 'helper:policy_digest')
assert.deepEqual(signingTranscripts, load('cellscript-builder-manifest.json').signing_transcripts)
const vectors = load('../../vector.json')
assert.deepEqual(vectors.map(v => v.operation), [1, 2, 2, 2, 2])
assert.equal(new Set(vectors.map(v => v.script)).size, 1)
assert.equal(new Set(vectors.map(v => v.digest)).size, 5)

for (const {packed, script, operation, digest, entry, descriptor} of vectors) {
  const tx = Buffer.from(packed, 'hex')
  const identity = Buffer.from(script, 'hex')
  const start = tx.readUInt32LE(4)
  const end = tx.readUInt32LE(8)
  assert.equal(start, 12)
  assert.equal(tx.readUInt32LE(0), tx.length)
  assert.ok(end > start && end < tx.length)
  assert.equal(Buffer.from(encodeEntryWitness('action', 'verify', [identity, operation])).toString('hex'), entry)
  const input = {
    personalization: Buffer.from('cs-cpc-auth-v1'), prefix: identity,
    spans: [{offset: start, length: end - start}], suffix: Buffer.alloc(0)
  }
  const hash = () => '0x' + Buffer.from(packedTranscriptDigest(0, tx, input)).toString('hex')
  assert.equal(hash(), digest)
  const review = reviewPackedTranscript(0, tx, input)
  assert.equal(review.descriptorHash, descriptor)
  assert.equal('0x' + review.digest, digest)
  assert.deepEqual(review.reads, input.spans)
  assert.deepEqual(review.excluded, [{offset: 0, length: start}, {offset: end, length: tx.length - end}])
  assert.equal(review.prefix, script)
  tx[tx.length - 1] ^= 1
  assert.equal(hash(), digest)
  tx[end - 1] ^= 1
  assert.notEqual(hash(), digest)
  tx[end - 1] ^= 1
  identity[0] ^= 1
  assert.notEqual(hash(), digest)
  identity[0] ^= 1
  input.personalization[0] ^= 1
  assert.notEqual(hash(), digest)
}
