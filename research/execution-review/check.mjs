// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
const read = name => JSON.parse(readFileSync(process.argv[2] + '/' + name + '.json'));
const receipt = read('receipt');
const previous = JSON.parse(readFileSync(process.argv[3]));
assert.equal(receipt.elf, previous.elf);
assert.equal(receipt.verifier, previous.verifier);
assert.equal(receipt.elf_bytes, previous.elf_bytes);
const sites = read('execution');
const expected = read('preflight');
const signed = read('signed');
const calls = read('observed');
assert.equal(sites.length, 98);
const descriptors = new Set();
let request = 0, review = 0;
for (const observed of sites) {
    const complete = observed.writer === null;
    const row = complete ? signed[review++] : expected[request++];
    assert.equal(observed.mode, row.mode);
    assert.equal(observed.step, row.step);
    const call = calls[row.step].call;
    assert.equal(observed.site, 0);
    assert.equal(observed.entry, call.entry);
    assert.equal(observed.resume, call.return);
    assert.equal(observed.exit, complete ? 0 : row.exit);
    assert.equal(observed.transaction, complete ? row.execution.transaction : row.probe);
    assert.equal(observed.digest, complete ? row.execution.call.digest : row.digest);
    if (!complete) assert.equal(observed.writer, row.writer);
    assert.match(observed.descriptor, /^[a-f0-9]{64}$/);
    descriptors.add(observed.descriptor);
}
assert.equal(request, 76);
assert.equal(review, 22);
console.log('Matched 98 VM observations to the admitted caller and SDK requests.', descriptors.size, 'distinct descriptors.');
