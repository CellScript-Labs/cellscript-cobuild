// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
const load = file => JSON.parse(readFileSync(process.argv[2]+'/'+file+'.json'));
const receipt=load('receipt'), calls=load('observed'), vectors=load('vector');
const steps=['initialize','migrate','hybrid','rotate','exercise'];
const typeControls=Object.keys(receipt.controls).filter(k=>receipt.controls[k].exit>0);
assert.equal(typeControls.length,21);
assert.deepEqual(Object.keys(calls).sort(), [...steps,...typeControls].sort());
assert.equal(vectors.length,steps.length);
for(const [i,name] of steps.entries()){
    const {children,call,type_cycles,exit}=calls[name];
    const {sessions,groups}=receipt[name];
    assert.equal(exit,0);
    assert.equal(groups[1].cycles,type_cycles);
    assert.equal(groups[1].images.length,children.length+1);
    assert.equal(vectors[i].digest,call.digest);
    assert.equal(call.prefix,groups[1].script);
    assert.equal(call.domain,'0x'+Buffer.from('cs-cpc-auth-v1').toString('hex'));
    assert.equal(call.suffix,'0x');
    const packed=Buffer.from(vectors[i].packed,'hex');
    assert.equal(call.start,12);
    assert.equal(call.size,packed.readUInt32LE(8)-12);
    for(const session of sessions){
        assert.equal(session.digest,call.digest);
        assert.equal(session.members.length,children.length);
        for(const [j,m] of session.members.entries()){
            assert.equal(m.verifier,calls[name].verifier);
            assert.equal(m.algorithm,children[j].algorithm);
            assert.equal(m.key,children[j].key+'00'.repeat(12));
        }
    }
}
assert.deepEqual(calls.rotate.children.map(c=>c.proof_bytes),[103,96,104,96]);
for(const name of typeControls){
    const row=calls[name],control=receipt.controls[name];
    assert.equal(row.transaction,control.transaction);
    assert.equal(row.exit,control.exit);
    assert.equal(row.call===null,control.exit===43);
    assert.equal(row.children.length>0,control.exit===48);
}
for(const row of Object.values(calls)){
    assert.equal(row.verifier,receipt.verifier);
    for(const child of row.children) assert.equal(child.digest,row.call.digest);
}
console.log('Checked five signed transitions and 21 Type refusals against their VM calls.');
