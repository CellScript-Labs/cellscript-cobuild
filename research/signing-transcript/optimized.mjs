// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'

const before = readFileSync(process.argv[3])
assert.equal(createHash('sha256').update(before).digest('hex'),
  'a22a79f205f4c38065bfea0f46030765e4476909af60173e5bd0b4d1050bedd0')
const prior = JSON.parse(before)
const actual = JSON.parse(readFileSync(process.argv[2]))
assert.equal(actual.length, 152)
assert.equal(prior.length, actual.length)
let matched = 0
for (const [i, original] of prior.entries()) {
  if (original.domain !== 'ckb-default-hash') {
    assert.deepEqual(actual[i], original)
    continue
  }
  // Keep the original source, descriptor, digest, fixed-operation counters
  // and fixture inputs. Permit exactly the reduction to the fixed operation.
  assert.deepEqual(actual[i], {
    ...original,
    personalized: original.ordinary,
    elf_sha256: original.ordinary.sha256,
    fixture_cycles: original.ordinary_fixture_cycles,
    elf: original.ordinary_elf
  })
  matched++
}
assert.equal(matched, 62)
console.log('Matched 62 fixed-domain executions exactly and reproduced all 90 remaining records.')
