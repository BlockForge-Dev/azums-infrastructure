"""Display-only adaptation requested by the founder; frozen guards stay intact.

Use the same retained Chrome profile and approved controller with viewport=null
and a new browser-evidence folder. No enrollment/provider/expiry field changes.
The old browser directory, all once markers and approved source are preserved.
"""
import argparse,difflib,hashlib,json,pathlib,sys
import enrollment_run as approved
import wallet_foreground as foreground
ROOT=approved.ROOT;BASE=approved.BASE;HERE=approved.HERE
FOLDER=BASE/'customer-enrollment-ca25da64-fit'
CONTROL=BASE/'customer-browser-display-fit'
def adapted_source():
    inputs=json.loads(approved.INPUTS.read_text())
    original=HERE/'customer_wallet_browser.cjs'
    assert approved.f.sha(original)==inputs['controls'][original.relative_to(ROOT).as_posix()]
    raw=original.read_text();a="const folder=BASE+'/customer-enrollment-ca25da64';";b='viewport:{width:1440,height:1000}'
    assert raw.count(a)==1 and raw.count(b)==1
    fitted=raw.replace(a,"const folder=BASE+'/customer-enrollment-ca25da64-fit';").replace(b,'viewport:null')
    return raw,fitted
def verify():
    approved.verify();original,fitted=adapted_source()
    assert (CONTROL/'controller.cjs').read_bytes()==fitted.encode()
    record=json.loads((CONTROL/'display-adaptation.json').read_text())
    assert record['fitted_sha256']==hashlib.sha256(fitted.encode()).hexdigest()
    assert record['approved_controller_sha256']==hashlib.sha256(original.encode()).hexdigest()
    return record
def prepare():
    approved.verify();original,fitted=adapted_source()
    assert not (approved.BROWSER/'passkey-once.json').exists() and not (approved.BROWSER/'begin-once.json').exists()
    assert not approved.FOLDER.exists(),'No display restart while enrollment has begun'
    CONTROL.mkdir();approved.f.backup.protect_private(CONTROL)
    (CONTROL/'controller.cjs').write_text(fitted,encoding='utf-8',newline='\n')
    record={'scope':'DISPLAY_ONLY_NO_NEW_EXTERNAL_AUTHORITY','user_request':'Founder reports sign-in card outside screen; only email is visible','parent_approval_reference':json.loads(approved.AUTH.read_text())['approval_reference'],'approved_controller_sha256':hashlib.sha256(original.encode()).hexdigest(),'fitted_sha256':hashlib.sha256(fitted.encode()).hexdigest(),'changes':['Native viewport instead of fixed 1440x1000','Separate browser evidence folder, preserving the old one'],'customer_profile_unchanged':True,'enrollment_candidate_unchanged':approved.spec.CANDIDATE,'provider_budget_unchanged':8,'scope_maximum_seconds_unchanged':900,'provider_calls':0,'enrollment_started':False}
    approved.f.controller.save(CONTROL/'display-adaptation.json',record)
    (CONTROL/'display-only.diff').write_text(''.join(difflib.unified_diff(original.splitlines(True),fitted.splitlines(True),fromfile='approved-browser.cjs',tofile='fitted-browser.cjs')),encoding='utf-8',newline='\n')
    verify();print(json.dumps(record),flush=True)
def main(action):
    if action=='prepare':prepare();return
    verify()
    if action=='foreground':foreground.FOLDER=FOLDER;foreground.measure();return
    approved.BROWSER=FOLDER
    approved.main(action)
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('action',choices=['prepare','foreground','open','freeze','close']);main(p.parse_args().action)
