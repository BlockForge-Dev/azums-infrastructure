"""Prepare uniquely named modules; never execute a live enrollment operation."""
import difflib,json,pathlib

HERE=pathlib.Path(__file__).resolve().parent
OLD=HERE/'enrollment69_clientfix'
NEW=HERE/'enrollment69_clientfix_v2'

def main():
    assert not NEW.exists();NEW.mkdir()
    mapping={'enrollment69_spec.py':'enrollment_clientfix_spec.py',
      'enrollment69_run.py':'enrollment_clientfix_run.py',
      'enrollment69_remote.py':'enrollment_clientfix_remote.py',
      'enrollment_preflight_v2.py':'enrollment_clientfix_preflight.py',
      'enrollment69_browser.cjs':'enrollment_clientfix_browser.cjs',
      'test_clientfix_enrollment.py':'test_bound_enrollment.py',
      'test_clientfix_preflight.py':'test_bound_preflight.py'}
    for before,after in mapping.items():
        original=(OLD/before).read_text();out=original
        if after.endswith('.py'):
            for a,b in [('enrollment69_run','enrollment_clientfix_run'),('enrollment69_spec','enrollment_clientfix_spec'),('enrollment69_remote','enrollment_clientfix_remote'),('enrollment_preflight_v2','enrollment_clientfix_preflight'),('enrollment69_browser.cjs','enrollment_clientfix_browser.cjs')]:out=out.replace(a,b)
            out=out.replace("runner.HERE.name=='enrollment69_clientfix'","runner.HERE.name=='enrollment69_clientfix_v2'")
        for a,b in [('wallet-enrollment69-clientfix-authorization.json','wallet-enrollment69-clientfix-v2-authorization.json'),('wallet-enrollment69-clientfix-inputs.json','wallet-enrollment69-clientfix-v2-inputs.json'),('WALLET-ENROLLMENT69-CLIENTFIX-APPROVAL.md','WALLET-ENROLLMENT69-CLIENTFIX-V2-APPROVAL.md')]:out=out.replace(a,b)
        if after=='enrollment_clientfix_run.py':
            needle="def verify():\n"
            assert out.count(needle)==1
            out=out.replace(needle,needle+"    assert pathlib.Path(spec.__file__).resolve().parent==HERE\n    assert spec.CANDIDATE=='17ef648e-f797-4556-b96f-25e988862b78'\n    assert spec.CONTINUATION=='966e19b6-b420-4176-8bb7-eec2c8409635'\n    assert spec.ABANDONMENT=='73791aac-4585-4bf1-bef8-8f2f1e6c891e'\n")
        if after.endswith('.py'):compile(out,after,'exec')
        (NEW/after).write_text(out,encoding='utf-8',newline='\n')
        (NEW/(after+'.diff')).write_text(''.join(difflib.unified_diff(original.splitlines(True),out.splitlines(True),fromfile='reviewed-v1/'+before,tofile='bound-v2/'+after)),encoding='utf-8')
    print(json.dumps({'status':'PREPARED_UNIQUE_MODULE_BINDING_NO_EXTERNAL_ACTIONS','folder':str(NEW)}))

if __name__=='__main__':main()
