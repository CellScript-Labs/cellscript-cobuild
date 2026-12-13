// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {packedTranscriptDigest, signingTranscripts} from './src/index.ts'
const load = f => JSON.parse(readFileSync(f, 'utf8'))
assert.equal(signingTranscripts.length, 1)
assert.deepEqual(signingTranscripts,load('cellscript-builder-manifest.json').signing_transcripts)
const cases = load('cases.json')
assert.ok(cases.length)
for (const {bytes,input,expected} of cases) {
  for (const key of ['prefix','suffix','personalization']) input[key] = Uint8Array.from(input[key])
  const packed = Buffer.from(bytes,'hex')
  const hash = () => Buffer.from(packedTranscriptDigest(0, packed, input)).toString('hex')
  assert.equal(hash(),expected)
  input.personalization[0] ^= 1
  assert.notEqual(hash(),expected)
}
