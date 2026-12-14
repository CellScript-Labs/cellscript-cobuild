// SPDX-License-Identifier: MIT
// Reconcile saved node observations with independently unpacked layouts.
// Offline review makes no RPC calls and cannot refresh chain evidence.
import assert from 'node:assert/strict'

const steps = ['initialize', 'migrate', 'hybrid', 'rotate', 'exercise']
const transaction = (row, raw, signed) => {
  assert.equal(row.raw_transaction_hash, raw)
  assert.equal(row.signed_serialized_transaction_hash, signed)
}

export function reviewNode (receipt, layouts, observed) {
  assert.deepEqual(observed.map(row => row.step), steps)
  assert.equal(layouts.length, 22)
  for (const { step, lanes, submission, confirmation, restored } of observed) {
    const { tx_hash: raw, status, cycles } = receipt[step]
    assert.equal(status.status, 'committed')
    const reservations = step === 'rotate' ? ['compact', 'full', 'extended'] : ['compact', 'full']
    const pending = new Set(['compiled-source', 'independent'].flatMap(mode => reservations.map(lane => mode + '/' + lane)))
    let chosen
    const costs = new Set()
    for (const { mode, lane, pool } of lanes) {
      assert.ok(pending.delete(mode + '/' + lane))
      const found = layouts.filter(x => x.step === step && x.mode === mode && x.lane === lane)
      assert.equal(found.length, 1)
      transaction(pool, raw, found[0].transaction)
      assert.equal(pool.schema, 'cellscript-protocol-bundle-tx-pool-v1')
      assert.equal(pool.state, 'TxPoolAcceptedProtocolBundleTx')
      assert.equal(pool.chain_evidence, 'tx-pool-accepted-uncommitted')
      assert.equal(pool.tx_pool_accepted, true)
      assert.equal(pool.fee_shannons, 0)
      assert.equal(pool.aggregate_dry_run_cycles, Number(cycles))
      assert.ok(Number.isSafeInteger(pool.tx_pool_cycles) && pool.tx_pool_cycles > 0)
      costs.add(pool.tx_pool_cycles)
      if (mode === 'independent' && lane === 'full') chosen = pool
    }
    assert.equal(pending.size, 0)
    assert.equal(costs.size, 1)
    assert.ok(chosen && chosen.bundle_hash)
    for (const row of [submission, confirmation]) {
      transaction(row, raw, chosen.signed_serialized_transaction_hash)
      assert.equal(row.bundle_hash, chosen.bundle_hash)
      assert.equal(row.submitted_transaction_hash, raw)
    }
    assert.equal(submission.schema, 'cellscript-protocol-bundle-submission-v1')
    assert.equal(submission.state, 'SubmittedProtocolBundleTx')
    assert.equal(submission.chain_evidence, 'submitted-uncommitted')
    assert.equal(submission.tx_pool_accepted, true)
    assert.equal(submission.committed, false)
    assert.equal(confirmation.schema, 'cellscript-protocol-bundle-confirmation-v1')
    assert.equal(confirmation.state, 'ConfirmedProtocolBundleTx')
    assert.equal(confirmation.committed, true)
    assert.equal(confirmation.network_chain_id, 'ckb_integration_test')
    assert.equal(confirmation.network_genesis_hash, receipt.genesis)
    assert.equal(confirmation.block_hash, status.block_hash)
    assert.equal(confirmation.block_number, Number(status.block_number))
    assert.equal(confirmation.transaction_index, Number(status.tx_index))
    assert.equal(confirmation.required_confirmation_count, 1)
    assert.equal(confirmation.confirmation_count, confirmation.observed_tip_number - confirmation.block_number + 1)
    assert.ok(confirmation.confirmation_count >= confirmation.required_confirmation_count)
    if (confirmation.confirmation_count === 1) assert.equal(confirmation.observed_tip_hash, status.block_hash)
    assert.equal(confirmation.canonical_status, 'committed-in-canonical-chain')
    assert.equal(confirmation.confirmation_status, 'required-depth-observed')
    assert.equal(confirmation.finality_claim, 'bounded-observation-not-absolute-finality')
    assert.equal(confirmation.chain_evidence, 'node-committed-confirmation-depth-observed')
    const identity = JSON.parse(restored.identity)
    assert.equal(identity.schema, 'cellscript-recovery-journal-identity-v2')
    assert.equal(identity.version, 2)
    assert.equal(identity.chain_id, confirmation.network_chain_id)
    assert.equal(identity.genesis_hash, receipt.genesis)
    assert.equal(identity.attempt, 0)
    assert.deepEqual(identity.policy, { maximum_rebuilds: 0, maximum_observations: 4, required_confirmations: 1 })
    transaction(identity, raw, chosen.signed_serialized_transaction_hash)
    assert.equal(identity.signing.kind, 'signing-session')
    assert.match(identity.signing.receipt, /^[0-9a-f]{64}$/)
    assert.equal(restored.substituted_body_rejected, true)
    assert.equal(restored.observations, 2)
    assert.equal(restored.reorgs, 0)
    for (const key of ['block_hash', 'block_number', 'transaction_index']) assert.equal(restored[key], confirmation[key])
    assert.equal(restored.depth, restored.tip_number - restored.block_number + 1)
    assert.equal(restored.depth, confirmation.confirmation_count)
    assert.equal(restored.tip_hash, confirmation.observed_tip_hash)
    assert.ok(restored.depth >= identity.policy.required_confirmations)
    if (restored.depth === 1) assert.equal(restored.tip_hash, restored.block_hash)
  }
}
