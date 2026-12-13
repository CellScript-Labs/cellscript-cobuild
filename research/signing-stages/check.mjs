// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {encodeEntryWitness, packedTranscriptDigest, signingTranscripts} from './src/index.ts'
const load = file => JSON.parse(readFileSync(file, 'utf8'))
assert.equal(signingTranscripts.length, 1)
assert.equal(signingTranscripts[0].entry, 'helper:approval_digest')
assert.deepEqual(signingTranscripts, load('cellscript-builder-manifest.json').signing_transcripts)
const {packed, length, entry, script, digest} = load('../../vector.json')
const tx = Buffer.from(packed, 'hex')
assert.equal(tx.readUInt32LE(4), 12)
assert.equal(tx.readUInt32LE(8), 12 + length)
const input = {
  personalization: Buffer.from('cs-approval-v1'),
  prefix: Buffer.alloc(0), suffix: Buffer.alloc(0),
  spans: [{offset: 12, length}]
}
const hash = () => '0x' + Buffer.from(packedTranscriptDigest(0, tx, input)).toString('hex')
assert.equal(hash(), digest)
tx[tx.length - 1] ^= 1
assert.equal(hash(), digest)
tx[12 + length - 1] ^= 1
assert.notEqual(hash(), digest)
assert.equal(Buffer.from(encodeEntryWitness('action', 'verify', [Buffer.from(script, 'hex'), 1])).toString('hex'), entry)
