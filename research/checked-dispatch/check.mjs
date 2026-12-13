// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
const read = file => JSON.parse(readFileSync(process.argv[2] + '/' + file + '.json'));
const signed = read('signed'), final = read('observed'), probes = read('preflight');
const rows = new Map();
for (const {step, mode, lane, execution} of signed) {
    const id = [step,mode,lane].join('/');
    assert(!rows.has(id));
    rows.set(id, execution);
    assert.deepEqual(execution,final[step]);
    assert.equal(execution.exit,0);
    const matches = probes.filter(p => p.wallet && p.mode === mode && p.step === step && p.lane === lane);
    assert.equal(matches.length,1);
    const [wallet] = matches;
    assert.equal(wallet.probe,wallet.candidate);
    assert.notEqual(execution.transaction,wallet.candidate);
    assert.equal(execution.call.digest,wallet.digest);
    assert.equal(execution.children.length,wallet.calls);
}
for (const step of ['initialize','migrate','hybrid','rotate','exercise']) {
    for (const mode of ['compiled-source','independent']) {
        for (const lane of step === 'rotate' ? ['compact','full','extended'] : ['compact','full']) {
            assert(rows.has([step,mode,lane].join('/')));
        }
    }
}
assert.equal(rows.size,22);
console.log('All 22 SDK reviews of signed candidates matched the measured final Type executions.');
