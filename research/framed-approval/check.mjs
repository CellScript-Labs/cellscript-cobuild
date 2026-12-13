// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {encodeEntryWitness, reviewSigningMessage, reviewSigningSite, signingTranscripts} from './src/index.ts'
const load = file => JSON.parse(readFileSync(file, 'utf8'))
assert.equal(signingTranscripts.length, 1)
assert.equal(signingTranscripts[0].entry, 'helper:approval_digest')
assert.deepEqual(signingTranscripts, load('cellscript-builder-manifest.json').signing_transcripts)
const {packed, length, entry, script, digest, reviews} = load('../../vector.json')
const tx = Buffer.from(packed, 'hex')
assert.equal(tx.readUInt32LE(4), 12)
assert.equal(tx.readUInt32LE(8), 12 + length)
assert.deepEqual(reviews.map(r => r.writer), [2,1,0])
const input = {
  mode: {kind:'blake2b256',personalization:[...Buffer.from('cs-approval-v2')]},
  prefix: [], suffix: [],
  parts: [
    {frame:'u32-le',span:{offset:12,length:4}},
    {frame:'u64-le',span:{offset:16,length:0}},
    {frame:'u64-le',span:{offset:16,length:length-4}}
  ]
}
assert.deepEqual(input, reviews[0].input)
for (const review of reviews) {
  const {message,descriptor} = review
  const check = () => review.writer === 2
    ? reviewSigningSite(0,tx,review.input)
    : reviewSigningMessage(tx,review.input)
  assert.deepEqual(check(), {message,descriptor})
  assert.equal('0x'+Buffer.from(message.digest).toString('hex'), review.digest)
  if (review.writer !== 2) {
    assert.deepEqual(review.input.parts,[{frame:'u64-le',span:{offset:tx.length-85,length:85}}])
    assert.throws(() => reviewSigningSite(0,tx,review.input))
  }
  tx[tx.length - 1] ^= 1
  if (review.writer === 2) assert.deepEqual(check().message, message)
  else assert.notDeepEqual(check().message, message)
  tx[tx.length - 1] ^= 1
}
assert.equal(digest, reviews[0].digest)
const missing = structuredClone(input)
missing.parts.splice(1,1)
assert.throws(() => reviewSigningSite(0,tx,missing))
assert.notDeepEqual(reviewSigningMessage(tx,missing).message, reviews[0].message)
tx[12 + length - 1] ^= 1
assert.notDeepEqual(reviewSigningSite(0,tx,input).message, reviews[0].message)
assert.equal(Buffer.from(encodeEntryWitness('action','verify',[Buffer.from(script,'hex'),1])).toString('hex'), entry)
