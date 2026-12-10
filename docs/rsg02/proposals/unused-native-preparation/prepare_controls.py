"""Materialize inert, reviewable controllers. Never launches SSH/browser/provider."""
import hashlib
import json
import re
from pathlib import Path
import release
import rollout

OLD=release.ROOT/'docs/rsg02/proposals/native72-execution'
HERE=release.HERE
W='f304f991-ba19-400b-85e6-334f6a06808c'
D='2f9b4852-0156-4c24-b3a0-b773225341e8'
REVIEW='49c1060f-197f-4b65-8f83-f47453be49a1'
POLICY=hashlib.sha256((release.ROOT/'docs/rsg02/UNUSED-NATIVE-PREPARATION-REVIEW.md').read_bytes()).hexdigest()


def put(name,text):
    path=HERE/name
    if path.exists():assert path.read_text(encoding='utf-8')==text,'Preserve existing controller '+name
    else:path.write_text(text,encoding='utf-8',newline='\n')
    if name.endswith('.py'):compile(text,name,'exec')


def bind(text):
    for a,b in [(rollout.OLD_SOURCE,rollout.SOURCE),('e285f262-5e19-464c-a2d4-526b01feec1c',W),
                ('fc85b43d-2f09-41c6-81a1-3f32c36a43ca',D),
                ('3db946481a5edfe4f79917b0c1a9ec6996827e073f5ada857f7c72154ea02a90',POLICY)]:text=text.replace(a,b)
    return text.replace('native72','native73').replace('NATIVE72','NATIVE73').replace('schema72','schema73').replace('SCHEMA72','SCHEMA73').replace('preparation72','preparation73').replace('api72','api73')


def main():
    operator=bind((release.OLD_HERE/'native_window_operator_command.py').read_text())
    put('operator_command.py',operator)
    service=(release.OLD_HERE/'native_window_service_spec.py').read_text()
    for name,value in [('SOURCE',rollout.SOURCE),('OLD_SOURCE',rollout.OLD_SOURCE),('OLD_IMAGE',rollout.OLD_IMAGE)]:
        service,count=re.subn(r'^'+name+r" = '[a-z0-9:]+'$",name+' = '+repr(value),service,flags=re.M);assert count==1
    put('service_spec.py',service)
    remote=bind((OLD/'remote.py').read_text()).replace("=='72|72'","=='73|73'")
    remote=remote.replace("require(self.sql(\"SELECT count(*) FROM turnkey_native_device_windows WHERE attempt_id='\"+G+\"';\")=='0', 'no previous native window may exist')",'''require(self.sql("SELECT count(*) FROM turnkey_native_device_windows WHERE attempt_id='"+G+"';")=='1', 'only the exact old unused window may exist')
        require(self.sql("SELECT count(*) FROM turnkey_native_device_windows WHERE id='e285f262-5e19-464c-a2d4-526b01feec1c' AND state='expired' AND closed_at IS NOT NULL AND dispatch_attempts=0 AND reserved_at IS NULL AND dispatch_started_at IS NULL AND provider_activity IS NULL;")=='1', 'old preparation must be conclusively never reserved')
        require(self.sql("SELECT count(*) FROM turnkey_native_provider_replies;")=='0', 'no previous provider reply may exist')
        require(self.sql("SELECT count(*) FROM turnkey_native_unused_preparation_reviews;")=='0', 'no prior replacement review may exist')''')
    remote=remote.replace("'window_started':False}","'window_started':False,'server_epoch':int(time.time())}")
    # Review is inserted by the isolated operator, never via runtime/DBA or API.
    append='''    def append_review(self, approval):
        require(not (self.folder/'replacement-review-started.json').exists(), 'replacement review already consumed')
        for key in ['founder_decision_sha256','reviewed_policy_sha256']:
            require(re.fullmatch('[a-f0-9]{64}',approval[key]) is not None, 'exact review digests required')
        issued,expires=approval['issued_epoch'],approval['expires_epoch']
        require(type(issued) is int and type(expires) is int and expires-issued==900, 'original fixed review expiry required')
        statement="INSERT INTO turnkey_native_unused_preparation_reviews(id,attempt_id,previous_window_id,replacement_window_id,replacement_disposition_id,founder_decision_sha256,reviewed_policy_sha256,issued_epoch,expires_epoch) VALUES('49c1060f-197f-4b65-8f83-f47453be49a1','"+G+"','e285f262-5e19-464c-a2d4-526b01feec1c','"+W+"','"+D+"','"+approval['founder_decision_sha256']+"','"+approval['reviewed_policy_sha256']+"',"+str(issued)+","+str(expires)+");"
        save(self.folder/'replacement-review-started.json',{'review_id':'49c1060f-197f-4b65-8f83-f47453be49a1','statement_sha256':hashlib.sha256(statement.encode()).hexdigest(),'automatic_retry':False})
        args=['docker','run','--pull=never','--rm','-i','--user','10001:10001','--network','azums-staging_backend',
          '--read-only','--memory','128m','--cpus','0.25','--pids-limit','64','--cap-drop','ALL','--security-opt','no-new-privileges:true',
          '--ulimit','core=0','--tmpfs','/tmp:size=16m','-e','PGCONNECT_TIMEOUT=5',
          '--mount','type=bind,source='+str(self.foundation/'private/operator_database_url')+',target=/run/secrets/operator_database_url,readonly',
          self.pg,'sh','-c','export PGOPTIONS="-c statement_timeout=10000 -c lock_timeout=1000"; exec psql "$(cat /run/secrets/operator_database_url)" -XqAt -v ON_ERROR_STOP=1']
        self.call(args,30,input=statement.encode())
        save(self.folder/'replacement-review-result.json',{'review_id':'49c1060f-197f-4b65-8f83-f47453be49a1','appended':True,'expires_epoch':expires})

'''
    remote=remote.replace('    def prepare(self):\n',append+'    def prepare(self):\n')
    remote=remote.replace("        result=self.command('prepare')","        self.append_review(approval)\n        result=self.command('prepare')")
    put('remote.py',remote)
    local=bind((OLD/'local.py').read_text())
    local=local.replace('import native_window_rollout as rollout','import rollout')
    local=local.replace("CASE=BASE/('native-create-'+W+('-unarmed-continuation-1' if CONTINUE_UNARMED else ''))","CASE=BASE/('native-create-'+W)")
    local=local.replace("IMAGE_FOLDER=BASE/'linux-6feb75ca9ac0-1ed876bd'","IMAGE_FOLDER=next(BASE.glob('linux-f351454ff632-*'))")
    local=local.replace('wallet-full-workflow-execution-decision.json','unused-native-preparation-execution-decision.json')
    local=local.replace("decision['status']=='APPROVED_FULL_ONE_UNFUNDED_WALLET_SEQUENCE' and decision['native_creation_limit']==1 and not decision['funds_authorized']","decision['status']=='APPROVED_EXACT_UNUSED_NATIVE_PREPARATION_EXECUTION' and decision['one_unfunded_creation_limit']==1 and not decision['funds_authorized']")
    local=local.replace("    installed=read(BASE/'staging-schema73-rollout/install-result.json')","    rollout.validate_decision(decision)\n    installed=read(BASE/'staging-schema73-rollout/install-result.json')")
    local=local.replace("'native_window_operator_command.py'","'operator_command.py'").replace("'native_window_service_spec.py'","'service_spec.py'")
    local=local.replace("raw=(HERE/filename).read_bytes()","raw=((pathlib.Path(__file__).parent if name in ['operator','service'] else HERE)/filename).read_bytes()")
    local=local.replace('    capsule.checked_scope(review,int(time.time()))',"    from clock_alignment import align\n    alignment=align(review['issued_epoch'],review['expires_epoch'])\n    save(CASE/'clock-alignment.json',alignment)\n    capsule.checked_scope(review,int(time.time()))")
    put('local.py',local)
    workflow=bind((OLD/'workflow.py').read_text())
    workflow=workflow.replace("CASE=local.BASE/('native-create-'+local.W+'-unarmed-continuation-1')","CASE=local.CASE")
    workflow=workflow.replace("SCRIPT),'--continue-unarmed','serve'","SCRIPT),'serve'").replace("SCRIPT),'--continue-unarmed','activate-review'","SCRIPT),'activate-review'").replace("SCRIPT),'--continue-unarmed','cleanup'","SCRIPT),'cleanup'")
    workflow=workflow.replace("    progress('FRESH_PROVIDER_RECONCILIATION_AND_WINDOW_PREPARATION')","    offset=preflight['result']['server_epoch']-time.time()\n    assert abs(offset)<=30, 'Clock preflight failed before issuing authority'\n    save_new(CASE/'clock-preflight.json',{'offset_seconds':offset,'maximum_absolute_offset':30,'authority_issued':False})\n    progress('FRESH_PROVIDER_RECONCILIATION_AND_WINDOW_PREPARATION')")
    workflow=workflow.replace("    assert result.returncode==0, 'Exact frozen native review must pass'","    with (CASE/'activate-review.private.stderr').open('xb') as log:log.write(result.stderr)\n    assert result.returncode==0, 'Exact frozen native review must pass; inspect retained private diagnostic'")
    workflow=workflow.replace('capture_output=True,timeout=15','capture_output=True,timeout=45')
    workflow=workflow.replace("progress('FRESH_PROVIDER_RECONCILIATION_AND_WINDOW_PREPARATION')","progress('FRESH_PROVIDER_RECONCILIATION_AND_WINDOW_PREPARATION',window_issued=None)")
    line="    result=subprocess.run([sys.executable,str(SCRIPT),'activate-review'],capture_output=True,timeout=45)"
    workflow=workflow.replace(line,"    progress('SERVER_WINDOW_PREPARED_CHECKING_FROZEN_REVIEW',window_issued=True,creation_submitted=False)\n    try:\n    "+line+"\n    except subprocess.TimeoutExpired as error:\n        with (CASE/'activate-review.private.stderr').open('xb') as log:log.write(error.stderr or b'')\n        raise")
    workflow=workflow.replace('wallet-full-workflow-execution-decision.json','unused-native-preparation-execution-decision.json')
    # Reuse the genuine customer driver/profile; no cookies/credentials copied.
    workflow=workflow.replace("folder=local.BASE/'customer-connection-2'","folder=local.rollout.prior.BASE/'customer-workflow'")
    workflow=workflow.replace("local.BASE/'native73-customer-2.cjs'","local.rollout.prior.BASE/'native72-customer-2.cjs'")
    workflow=workflow.replace("anchor=\"const folder=BASE+'/customer-connection-2';\"","anchor=\"const folder=BASE+'/customer-connection-2';\"")
    workflow=workflow.replace("source.replace(anchor,\"const folder=BASE+'/customer-workflow';\")","source.replace(anchor,\"const folder=\"+repr(str(folder).replace('\\\\','/'))+\";\")")
    put('workflow.py',workflow)
    provider=(OLD/'provider.cjs').read_text()
    first="const CASE=";start=provider.index(first);end=provider.index('\n',start)
    provider=provider[:start]+"const CASE="+json.dumps(str(release.BASE/('native-create-'+W)).replace('\\','/'))+';'+provider[end:]
    provider=provider.replace('â€”','\\u2014')
    put('provider.cjs',provider)
    print(json.dumps({'status':'INERT_LOCAL_CONTROLLERS_MATERIALIZED','provider_queries':0,'ssh_sessions':0,'policy_sha256':POLICY}))


if __name__=='__main__':main()
