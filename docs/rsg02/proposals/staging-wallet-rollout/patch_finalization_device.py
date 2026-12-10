"""Bind the existing native Turnkey helper to the distinct accepted-key window."""
import prepare_finalization_source as prep


def main():
    path = prep.SOURCE / 'tools/turnkey-oneoff-device.mjs'
    text = path.read_text()
    old = "    const c = continuation, hex = v => typeof v === 'string' && /^[a-f0-9]{64}$/.test(v);"
    new = old + """
    if (c.accepted_registration_finalization !== undefined && typeof c.accepted_registration_finalization !== 'boolean') fail();
    const finalizing = c.accepted_registration_finalization === true;
    let creationDeadline = c.scope_expires_epoch;
    if (finalizing) {
      if (attempt !== '314db30e-3943-47f9-9409-8db7f479451b' ||
          c.authorization_id !== 'e49d57b6-a3e0-4fba-b438-fbbdabf17b81' ||
          c.predecessor_id !== 'f1577464-b68b-43c1-abc2-da162d1b7f17' ||
          c.proof_kind !== 'bounded_original_request_not_accepted' ||
          c.finalization_original_scope_expired !== true ||
          !Number.isSafeInteger(c.finalization_issued_epoch) || !Number.isSafeInteger(c.finalization_expires_epoch) ||
          c.finalization_issued_epoch < c.scope_expires_epoch || c.finalization_issued_epoch * 1000 > start ||
          c.finalization_expires_epoch <= c.finalization_issued_epoch ||
          c.finalization_expires_epoch - c.finalization_issued_epoch > 900 ||
          c.finalization_expires_epoch !== c.intent_expires_epoch) fail();
      creationDeadline = c.finalization_expires_epoch;
    }
"""
    assert text.count(old) == 1
    text = text.replace(old, new)
    old = 'end > Math.min(c.scope_expires_epoch,c.intent_expires_epoch) * 1000'
    assert text.count(old) == 1
    text = text.replace(old, 'end > Math.min(creationDeadline,c.intent_expires_epoch) * 1000')
    old = "    'Create ONE UNFUNDED customer workspace with Solana and EVM accounts.\\n' +"
    new = old + "\n    (continuation?.accepted_registration_finalization === true ? 'Use the already accepted customer passkey under one fresh creation window; the prior enrollment expiry is retained.\\n' : '') +"
    assert text.count(old) == 1
    text = text.replace(old, new)
    path.write_text(text, encoding='utf-8', newline='\n')
    tests = prep.SOURCE / 'tools/turnkey-oneoff-device.test.mjs'
    with tests.open('a', encoding='utf-8') as out:
        out.write("""
function finalizationReview(){
  const {now,v}=closedWindowReview(),id='314db30e-3943-47f9-9409-8db7f479451b';
  v.plan.id=id;v.reservation.id=id;v.plan.parameters.subOrganizationName=`Azums staging control proof ${id}`;
  v.reservation.intent_sha256=digest(canonical(v.plan.parameters));
  Object.assign(v.reservation.continuation,{authorization_id:'e49d57b6-a3e0-4fba-b438-fbbdabf17b81',candidate_id:id,
    intent_sha256:v.reservation.intent_sha256,scope_expires_epoch:(now-120000)/1000,
    accepted_registration_finalization:true,finalization_issued_epoch:(now-60000)/1000,
    finalization_expires_epoch:(now+600000)/1000,finalization_original_scope_expired:true});
  return {now,v};
}
test('accepted registration uses a new bounded creation window without rewriting its expired preparation',async()=>{
  const {now,v}=finalizationReview(),h=harness({now});
  const old=v.reservation.continuation.scope_expires_epoch;
  assert(old*1000<now);
  assert.equal((await h.run(v)).state,'submitted_requires_rust_reconciliation');
  assert.equal(v.reservation.continuation.scope_expires_epoch,old);
  assert.equal(h.seen.fetch.length,1);assert.equal(h.seen.get,1);
  await assert.rejects(h.run(v),/already opened/);assert.equal(h.seen.fetch.length,1);
});
test('a stale key alone never extends scope or opens a device without the exact finalization proof',async()=>{
  for(const change of [c=>{delete c.accepted_registration_finalization;},c=>{c.accepted_registration_finalization=false;},
    c=>{c.accepted_registration_finalization='true';},c=>{c.authorization_id='33333333-3333-4333-8333-333333333333';},
    c=>{c.finalization_original_scope_expired=false;},c=>{c.finalization_issued_epoch+=600;},
    c=>{c.finalization_expires_epoch+=901;},c=>{c.predecessor_id='ff2cd097-f846-4453-b395-a2c944c85771';}]){
    const {now,v}=finalizationReview(),h=harness({now});change(v.reservation.continuation);
    await assert.rejects(h.run(v));assert.equal(h.seen.get,0);assert.equal(h.seen.fetch.length,0);
  }
});
""")
    print('APPLIED_LOCAL_DEVICE_FINALIZATION_BINDING', flush=True)


if __name__ == '__main__':
    main()
