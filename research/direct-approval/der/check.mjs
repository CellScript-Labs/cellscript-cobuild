// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import * as sdk from './src/index.ts'
const load = file => JSON.parse(readFileSync(file, 'utf8'))
assert.ok(!('signingTranscripts' in sdk) && !('reviewSigningSite' in sdk))
assert.ok(!('signing_transcripts' in load('cellscript-builder-manifest.json')))
const {packed, length, entry, script, reviews} = load('../../vector.json')
const tx = Buffer.from(packed, 'hex')
assert.equal(tx.readUInt32LE(4), 12)
assert.equal(tx.readUInt32LE(8), 12 + length)
assert.deepEqual(reviews.map(r => r.writer), [2,1,0])
const input = {
  mode: {kind:'blake2b256',personalization:[...Buffer.from('ckb-default-hash')]},
  prefix: [...Buffer.from('cs-der-v1')], suffix: [33],
  parts: [
    {frame:'u32-le',span:{offset:12,length:4}},
    {frame:'u64-le',span:{offset:16,length:0}},
    {frame:'u64-le',span:{offset:16,length:length-4}}
  ]
}
assert.deepEqual(input, reviews[0].input)
const width = Number(process.env.DER_WIDTH)
assert.ok([70,71].includes(width))
for (const review of reviews) {
  const {message,descriptor} = review
  const check = () => sdk.reviewSigningMessage(tx,review.input)
  assert.deepEqual(check(), {message,descriptor})
  if (review.writer !== 2) {
    assert.deepEqual(review.input.parts,[{frame:'u64-le',span:{offset:tx.length-width-20,length:width+20}}])
    assert.equal(message.kind,'blake2b256')
  } else {
    assert.equal(message.kind,'blake2b256')
    assert.equal(message.digest.length,32)
    assert.ok(!('bytes' in message))
  }
  tx[tx.length - 1] ^= 1
  if (review.writer === 2) assert.deepEqual(check().message, message)
  else assert.notDeepEqual(check().message, message)
  tx[tx.length - 1] ^= 1
}
const missing = structuredClone(input)
missing.parts.splice(1,1)
assert.notDeepEqual(sdk.reviewSigningMessage(tx,missing).message, reviews[0].message)
tx[12 + length - 1] ^= 1
assert.notDeepEqual(sdk.reviewSigningMessage(tx,input).message, reviews[0].message)
assert.equal(Buffer.from(sdk.encodeEntryWitness('action','verify',[Buffer.from(script,'hex'),1])).toString('hex'), entry)
