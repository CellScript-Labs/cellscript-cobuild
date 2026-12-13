// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import * as sdk from './src/index.ts'
const {packedTranscriptDigest, signingTranscripts} = sdk
const load = f => JSON.parse(readFileSync(f, 'utf8'))
assert.equal(signingTranscripts.length, 1)
assert.deepEqual(signingTranscripts,load('cellscript-builder-manifest.json').signing_transcripts)
const cases = load('cases.json')
assert.ok(cases.length)
for (const {bytes,input,expected,descriptor} of cases) {
  for (const key of ['prefix','suffix','personalization']) input[key] = Uint8Array.from(input[key])
  const packed = Buffer.from(bytes,'hex')
  const hash = () => Buffer.from(packedTranscriptDigest(0, packed, input)).toString('hex')
  assert.equal(hash(),expected)
  if (process.env.GTP_REVIEW) {
    const info = sdk.reviewPackedTranscript(0,packed,input)
    assert.equal(info.digest,expected)
    assert.equal(info.descriptorHash,descriptor)
    assert.deepEqual(info.reads,input.spans)
    assert.deepEqual(info.excluded,[{offset:0,length:input.spans[0].offset}])
  }
  input.personalization[0] ^= 1
  assert.notEqual(hash(),expected)
}
