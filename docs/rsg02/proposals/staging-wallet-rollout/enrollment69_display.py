"""Display/startup-only adaptation; preserve frozen enrollment authority/guards."""
import argparse,difflib,hashlib,json,subprocess
import enrollment69_run as runner

CONTROL=runner.BASE/'enrollment69-browser-visible-v2'
BROWSER=runner.BASE/('customer-enrollment-'+runner.spec.CANDIDATE+'-visible-v2')

def adapted():
    old=(runner.HERE/'enrollment69_browser.cjs').read_text();new=old
    folder="const folder=BASE+'/preparation-replacement-local/customer-enrollment-"+runner.spec.CANDIDATE+"';"
    assert new.count(folder)==1
    new=new.replace(folder,"const folder=BASE+'/preparation-replacement-local/customer-enrollment-"+runner.spec.CANDIDATE+"-visible-v2';")
    unauthorized="if(r.status()===401)return {founder_authenticated:false,mfa_verified:false,workspace_member:false};"
    assert new.count(unauthorized)==1
    new=new.replace(unauthorized,"if([401,403].includes(r.status()))return {founder_authenticated:false,mfa_verified:false,workspace_member:false,access_blocked:r.status()===403};")
    goto="await page.goto(origin+'/app/wallets',{waitUntil:'networkidle'});"
    assert new.count(goto)==1
    new=new.replace(goto,"try{const response=await page.goto(origin+'/app/wallets',{waitUntil:'domcontentloaded',timeout:60000});state.page_http_status=response?.status();}catch(error){state.navigation_failure_type=error.name;}")
    initial="state.phase='customer_page_open';await status();"
    assert new.count(initial)==1
    new=new.replace(initial,"state.phase='customer_page_open';try{await status();}catch(error){Object.assign(state,{founder_authenticated:false,mfa_verified:false,workspace_member:false,session_check_failure_type:error.name});save();}")
    return old,new

def verify():
    runner.verify();old,new=adapted()
    assert (CONTROL/'controller.cjs').read_bytes()==new.encode()
    meta=json.loads((CONTROL/'adaptation.json').read_text());assert meta['controller_sha256']==hashlib.sha256(new.encode()).hexdigest()
    assert not meta['scope_or_provider_authority_changed']

def prepare():
    runner.verify();assert not runner.RUN.exists(),'No browser repair after enrollment dispatch'
    original=runner.BROWSER
    assert not any((original/n).exists() for n in ('begin-once.json','passkey-once.json'))
    assert json.loads((original/'public-state.json').read_text())['phase']=='browser_startup_failed'
    old,new=adapted();assert not CONTROL.exists();CONTROL.mkdir();runner.rollout.gate.approved.f.backup.protect_private(CONTROL)
    (CONTROL/'controller.cjs').write_text(new,encoding='utf-8',newline='\n')
    (CONTROL/'display-only.diff').write_text(''.join(difflib.unified_diff(old.splitlines(True),new.splitlines(True),fromfile='frozen-browser',tofile='display-startup-adapter')),encoding='utf-8')
    runner.save(CONTROL/'adaptation.json',{'scope':'DISPLAY_STARTUP_ONLY','controller_sha256':hashlib.sha256(new.encode()).hexdigest(),'original_sha256':hashlib.sha256(old.encode()).hexdigest(),'scope_or_provider_authority_changed':False,'customer_profile_unchanged':True,'provider_requests':0,'ssh_sessions':0,'failed_browser_preserved':True,'security_protection_bypassed':False})
    verify();print(json.dumps({'status':'PASS_PREPARED_DISPLAY_ADAPTATION_ONLY','provider_requests':0}))

def main(action):
    if action=='prepare':prepare();return
    verify();runner.BROWSER=BROWSER
    if action=='browser-open':
        assert not BROWSER.exists();subprocess.run(['node',str(CONTROL/'controller.cjs'),'--open'],check=True);return
    runner.main(action)

if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('action',choices=['prepare','browser-open','browser-close','status','focus','begin','passkey','verify_saved','capture','open','freeze','close']);main(p.parse_args().action)
