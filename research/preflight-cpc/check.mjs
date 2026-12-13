// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
const read = file => JSON.parse(readFileSync(process.argv[2] + '/' + file + '.json'));
const steps = ['initialize','migrate','hybrid','rotate','exercise'];
const probes = read('preflight'), final = read('observed'), receipt = read('receipt');
let cursor = 0;
for (const name of steps) {
    const {children,call,verifier} = final[name];
    const count = children.length;
    for (const size of ['compact','full']) {
        const lanes = name === 'rotate' && size === 'full' ? ['full','partial','extended'] : [size];
        const byMode = [];
        for (const session of receipt[name].sessions) {
            const observed = [];
            for (const lane of lanes) {
                const first = lane === 'extended' ? 3 : 0;
                const limit = lane === 'partial' ? count : count + 1;
                for (let writer = first; writer < limit; ++writer) {
                    const {mode, ...row} = probes[cursor++];
                    assert.equal(mode, session.mode);
                    assert.equal(row.step, name);
                    assert.equal(row.lane, lane);
                    assert.equal(row.writer, writer);
                    assert.equal(row.digest, call.digest);
                    assert.equal(row.verifier, verifier);
                    assert.equal(row.wallet, writer === count);
                    assert.equal(row.request_digest, row.wallet ? session.wallet : session.digest);
                    assert.equal(row.calls, Math.min(writer + 1, count));
                    assert.equal(row.exit, row.wallet ? 0 : 48);
                    const child = children[row.calls-1];
                    for (const key of ['key','algorithm','digest','id']) assert.equal(row.last[key], child[key]);
                    if (row.wallet) {
                        assert.equal(row.candidate, row.probe);
                        assert.deepEqual(row.last,child);
                    } else {
                        assert.notEqual(row.last.proof_hash, child.proof_hash);
                        assert.equal(row.last.proof_bytes, child.algorithm === 0 ? 104 : 96);
                    }
                    observed.push(row);
                }
            }
            byMode.push(observed);
        }
        assert.equal(byMode.length,2);
        assert.deepEqual(...byMode);
    }
}
assert.equal(cursor,76);
assert.equal(probes.length,cursor);
console.log('Checked all 76 preflight records including partial rotation, extension and wallet dispatch.');
