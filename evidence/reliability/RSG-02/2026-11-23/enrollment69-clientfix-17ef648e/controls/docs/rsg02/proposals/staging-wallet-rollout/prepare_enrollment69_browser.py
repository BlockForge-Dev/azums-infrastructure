"""Prepare, never launch, a reviewed browser controller for the replacement."""
import difflib,hashlib,pathlib
import enrollment69_run as runner

def source():
    original=(runner.HERE/'customer_wallet_browser.cjs').read_text()
    out=original
    swaps={
      "const folder=BASE+'/customer-enrollment-ca25da64';":"const folder=BASE+'/preparation-replacement-local/customer-enrollment-"+runner.spec.CANDIDATE+"';",
      "const candidate='ca25da64-0a28-4d4c-91d6-fcd2b32d3670';":"const candidate='"+runner.spec.CANDIDATE+"';",
      'wallet-enrollment-preparation-authorization.json':'wallet-enrollment69-authorization.json',
      'APPROVED_EXACT_ENROLLMENT_PREPARATION_ONLY':'APPROVED_EXACT_SCHEMA69_REPLACEMENT_PREPARATION_ONLY',
      'WALLET-ENROLLMENT-PREPARATION-APPROVAL.md':'WALLET-ENROLLMENT69-APPROVAL.md',
      'wallet-enrollment-preparation-inputs.json':'wallet-enrollment69-inputs.json',
      'auth.inputs_manifest_sha256':'auth.inputs_sha256',
      "BASE+'/enrollment-'+candidate+'/open-result.json'":"BASE+'/preparation-replacement-local/enrollment-'+candidate+'/open-result.json'",
      'opened.result.status':'opened.status',
      'opened.result.expires_epoch':'opened.expires_epoch',
      'founder_unfunded_ca25da64':'founder_unfunded_9402a069',
      'viewport:{width:1440,height:1000}':'viewport:null'}
    for old,new in swaps.items():
        assert old in out,old
        if old not in ('opened.result.expires_epoch',):assert out.count(old)==1,(old,out.count(old))
        out=out.replace(old,new)
    needle='fs.mkdirSync(folder,{recursive:false});'
    assert out.count(needle)==1
    guard="""const frozen=JSON.parse(fs.readFileSync(ROOT+'/docs/rsg02/wallet-enrollment69-inputs.json','utf8'));
for(const [name,digest] of Object.entries(frozen.controls))assert.equal(sha(ROOT+'/'+name),digest);
assert.equal(frozen.candidate_id,candidate);
"""
    out=out.replace(needle,guard+needle)
    return original,out

def main():
    original,out=source();target=runner.HERE/'enrollment69_browser.cjs'
    assert not target.exists();target.write_text(out,encoding='utf-8',newline='\n')
    (runner.HERE/'enrollment69_browser.diff').write_text(''.join(difflib.unified_diff(original.splitlines(True),out.splitlines(True),fromfile='previous-approved-browser',tofile='replacement-enrollment-browser')),encoding='utf-8')
    print(hashlib.sha256(target.read_bytes()).hexdigest())

if __name__=='__main__':main()
