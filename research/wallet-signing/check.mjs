// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict'
import {readFileSync, copyFileSync} from 'node:fs'
import {join} from 'node:path'

const [dir, output, resizeOutput] = process.argv.slice(2)
const read = file => JSON.parse(readFileSync(join(dir,file)))
const receipt = read('receipt.json'), signed = read('signed.json')
const rows = read('wallet-stages.json')
assert.equal(rows.length,98)
assert.equal(signed.length,22)
const ids = new Set()
let count = 0
for (const step of ['initialize','migrate','hybrid','rotate','exercise']) {
  const tx = receipt[step]
  assert.equal(tx.status.status,'committed')
  for (const mode of ['compiled-source','independent']) {
    const session = tx.sessions.find(s => s.mode === mode)
    const n = session.members.length
    const lanes = step === 'rotate' ? ['compact','full','partial','extended'] : ['compact','full']
    for (const lane of lanes) {
      const match = r => r.step === step && r.mode === mode && r.lane === lane
      const records = rows.filter(match)
      const writers = Array.from({length:n},(_,i) => i)
      const expected = lane === 'partial' ? writers : [...(lane === 'extended' ? [3] : writers), n, null]
      assert.deepEqual(records.map(r => r.writer),expected)
      for (const {writer,review} of records) {
        count++
        assert.equal(review.context,session.context)
        assert.equal(review.prior,writer ?? n+1)
        if (writer === null) {
          assert.equal(review.stage,'assembled')
          assert.deepEqual(review.pending,[])
          assert.equal(review.requestId,null)
          assert.equal(review.digest,null)
          const executions = signed.filter(match)
          assert.equal(executions.length,1)
          assert.equal(review.packed,executions[0].execution.transaction)
          assert.equal(executions[0].execution.exit,0)
        } else {
          const wallet = writer === n
          assert.match(review.requestId,/^0x[0-9a-f]{64}$/)
          // The extension and full-width lanes return to the same unsigned
          // proposal. The last writer and wallet must recover their IDs.
          if (lane === 'extended') {
            const prior = rows.find(r => r.mode === mode && r.step === step && r.lane === 'full' && r.writer === writer)
            assert.equal(review.requestId,prior.review.requestId)
          } else {
            assert(!ids.has(review.requestId))
            ids.add(review.requestId)
          }
          assert.equal(review.stage,wallet ? 'wallet' : 'policy')
          assert.equal(review.digest,wallet ? session.wallet : session.digest)
          assert.deepEqual(review.pending,wallet ? [n] : writers.slice(writer))
          assert.equal(review.packed,null)
        }
      }
    }
  }
}
assert.equal(count,rows.length)
copyFileSync(join(dir,'wallet-stages.json'),output)
console.log('Verified 76 pre-dispatch requests and 22 signed reconstructions against the measured groups')
const reviews = read('wallet-resizes.json')
assert.equal(reviews.length,2)
for (const mode of ['compiled-source','independent']) {
  const review = reviews.find(p=>p.mode===mode)
  const session = receipt.rotate.sessions.find(s=>s.mode===mode)
  assert.equal(review.digest,session.digest)
  assert.equal(review.context,session.context)
  assert.equal(review.descriptor,session.descriptor)
  assert.deepEqual(review.writers.map(w=>w.member),session.members)
  assert.deepEqual(review.writers.map(w=>w.status),['eligible','eligible','eligible','seal-changed'])
  assert.deepEqual(review.writers.map(w=>w.before.length),[108,96,108,1])
  assert.deepEqual(review.writers.map(w=>w.after.length),[108,96,108,96])
}
copyFileSync(join(dir,'wallet-resizes.json'),resizeOutput)
console.log('Replayed both partial policy changes and compared all unsigned and partially signed commitments')
