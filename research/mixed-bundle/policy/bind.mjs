// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'

const reviewed = JSON.parse(readFileSync(new URL('identities.json', import.meta.url), 'utf8')).current
export function bind(manifest, codeHash) {
  assert.equal(codeHash, '0x' + reviewed.identity.artifact_hash, 'deployment')
  assert.deepEqual(manifest.policy_artifact, reviewed.policy)
  for (const [field, expected] of Object.entries(reviewed.identity)) {
    assert.equal(manifest[field], expected, field)
  }
}
