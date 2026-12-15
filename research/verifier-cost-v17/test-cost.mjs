// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'

const base = fileURLToPath(new URL('.', import.meta.url))
const scratch = mkdtempSync(join(tmpdir(), 'cpc-cost-'))
const run = () => spawnSync(process.execPath, [join(base, 'cost.mjs'), scratch], { encoding: 'utf8' })
try {
  for (const id of ['a', 'b']) {
    for (const suffix of ['', '-events', '-node']) {
      const name = id + suffix + '.json'
      writeFileSync(join(scratch, name), readFileSync(join(base, name)))
    }
  }
  const result = run()
  assert.equal(result.status, 0, result.stderr)
  assert.equal(result.stdout, readFileSync(join(base, 'cost.json'), 'utf8'))

  const refuse = (name, change) => {
    const path = join(scratch, name + '.json')
    const original = readFileSync(path, 'utf8')
    const rows = JSON.parse(original)
    change(rows)
    writeFileSync(path, JSON.stringify(rows))
    const failed = run()
    assert.equal(failed.status, 1)
    assert.match(failed.stderr, /ERR_ASSERTION/)
    writeFileSync(path, original)
  }
  refuse('a', r => { r.rotate.groups[1].scheduler_and_loading_cycles++ })
  refuse('a', r => { r.migrate.groups[1].images[0].syscalls['2602']-- })
  refuse('b', r => { r.hybrid.groups[1].images[1].sha256 = r.hybrid.groups[1].images[0].sha256 })
  refuse('b-node', rows => {
    rows[0].confirmation.signed_serialized_transaction_hash = rows[1].confirmation.signed_serialized_transaction_hash
  })
  refuse('a-events', rows => {
    rows.find(e => e.step === 'rotate' && e.writer === null).children.at(-1).status = 1
  })
  console.log('Verified ten cost rows and five refusal controls.')
} finally {
  rmSync(scratch, { recursive: true, force: true })
}
