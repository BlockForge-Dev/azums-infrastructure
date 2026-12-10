"""Exercise migration 67 and concurrency only in a disposable local PostgreSQL."""
import argparse
import concurrent.futures
import hashlib
import json
import os
import re
from pathlib import Path
import secrets
import subprocess
import time
import uuid

from rsg01_baseline import protect_private
from rsg02_release import ROOT, sha, write
from rsg02_encrypted_backup import PG

ORG='ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8'
OWNER='163af4f1-ed18-4aad-ba8f-a791e2464c2e'
PARENT='60d45888-5f74-48f4-bfcf-104c6ff09050'
DEVICE='97c7d707-69c2-4a17-9bca-0e9b5cf67f2e'
OLD=str(uuid.UUID(int=40));OLD_ENROLL=str(uuid.UUID(int=41))
AUTH=str(uuid.UUID(int=42));CANDIDATE=str(uuid.UUID(int=43));ENROLL=str(uuid.UUID(int=44))
ACTIVITY=str(uuid.UUID(int=45));SCOPE='b'*64;REG='c'*64
OLD_DOCUMENT=json.dumps({'subOrganizationName':'Original isolated continuation'},separators=(',',':'))
NEW_DOCUMENT=json.dumps({'subOrganizationName':'Reviewed isolated continuation'},separators=(',',':'))
def h(s):return hashlib.sha256(s.encode()).hexdigest()
def literal(s):return "'"+s.replace("'","''")+"'"


def main(base):
    global AUTH,CANDIDATE,SCOPE,REG
    base=base.resolve();assert base.is_relative_to(ROOT/'.local/rsg02')
    folder=base/('continuation-storage-'+uuid.uuid4().hex[:10]);folder.mkdir();protect_private(folder)
    name='azums-continuation-'+uuid.uuid4().hex[:10];user='azums_continuation'
    migrations=sorted((ROOT/'migrations').glob('*.sql'))
    assert len(migrations)==67
    source_hashes={p.relative_to(ROOT).as_posix():sha(p) for p in migrations}
    deadline=time.monotonic()+900;begin=time.monotonic();facts=[];created=False;status='FAIL'
    def command(args,check=True,**kwargs):
        p=subprocess.run(args,capture_output=True,timeout=min(kwargs.pop('timeout',90),max(1,deadline-time.monotonic())),**kwargs)
        if check and p.returncode:raise RuntimeError('isolated continuation storage command failed; no raw fixture/credential output emitted')
        return p
    def sql(statement,db=user,check=True):return command(['docker','exec','-i',name,'psql','-XqAt','-v','ON_ERROR_STOP=1','-U',user,'-d',db],input=statement.encode(),check=check)
    def proof(kind='expired_without_reservation',**changes):
        p={'predecessor_id':OLD,'provider_parent':PARENT,'original_intent_sha256':h(OLD_DOCUMENT),'observed_epoch':int(sql('SELECT floor(extract(epoch FROM clock_timestamp()))').stdout),'complete_activity_inventory':True,'complete_child_inventory':True,'credential_lookup_empty':True,'before_sha256':h('[]'),'after_sha256':h('[]'),'matching_creation_count':0 if kind=='expired_without_reservation' else 1,'original_dispatch_not_reserved':kind=='expired_without_reservation','activity_id':None if kind=='expired_without_reservation' else ACTIVITY,'activity_status':'not_submitted' if kind=='expired_without_reservation' else 'ACTIVITY_STATUS_REJECTED','activity_exact_intent_and_window':kind!='expired_without_reservation','activity_has_no_result':True}
        p.update(changes);return p
    def approval(p,kind='expired_without_reservation'):
        document=json.dumps(p,separators=(',',':'),sort_keys=True)
        return f"INSERT INTO turnkey_continuation_approvals(id,predecessor_id,candidate_id,organization_id,owner_id,provider_parent,original_intent_sha256,manual_scope_sha256,founder_approval_sha256,request_sha256,proof_kind,provider_activity,evidence_document,evidence_sha256,issued_epoch,expires_epoch) VALUES('{AUTH}','{OLD}','{CANDIDATE}','{ORG}','{OWNER}','{PARENT}','{h(OLD_DOCUMENT)}','{SCOPE}','{'a'*64}','{'d'*64}','{kind}',{literal(ACTIVITY) if kind!='expired_without_reservation' else 'NULL'},{literal(document)},'{h(document)}',floor(extract(epoch FROM clock_timestamp()))-1,floor(extract(epoch FROM clock_timestamp()))+300);"
    def original_digest(db):
        return sql(f"SELECT encode(sha256(convert_to(jsonb_build_object('guard',(SELECT to_jsonb(g) FROM turnkey_oneoff_creations g WHERE id='{OLD}'),'enrollment',(SELECT to_jsonb(e) FROM native_wallet_enrollments e WHERE id='{OLD_ENROLL}'),'events',(SELECT jsonb_agg(to_jsonb(v) ORDER BY id) FROM turnkey_oneoff_events v WHERE attempt_id='{OLD}'))::text,'UTF8')),'hex');",db).stdout.strip()
    def seed(db,kind):
        sql(f"CREATE DATABASE {db} TEMPLATE {user};")
        dispatch=0 if kind=='expired' else 1
        reserved='NULL' if dispatch==0 else "clock_timestamp()-interval '21 minutes'"
        sql(f"INSERT INTO organizations(id,name) VALUES('{ORG}','Isolated continuation QA'); INSERT INTO iam_users(id,email,display_name,password_hash,email_verified,mfa_cipher) VALUES('{OWNER}','continuation@example.test','Local QA','unusable-test-hash',true,decode('01','hex')); INSERT INTO iam_memberships(organization_id,user_id,role) VALUES('{ORG}','{OWNER}','owner'); INSERT INTO native_wallet_enrollments(id,organization_id,created_by,environment,customer_reference,idempotency_hash,request_sha256,challenge,expected_origin,state,manual_attempt_id,manual_parent,manual_scope_sha256,expires_at) VALUES('{OLD_ENROLL}','{ORG}','{OWNER}','staging','original',repeat('1',64),repeat('2',64),'synthetic','https://staging.getazums.com','awaiting_credential','{OLD}','{PARENT}','{SCOPE}',clock_timestamp()-interval '20 minutes'); INSERT INTO turnkey_oneoff_creations(id,organization_id,owner_id,provider_parent,activity_type,child_name,intent_document,intent_sha256,before_child_ids,before_sha256,armed_at,expires_at,state,dispatch_attempts,reserved_at,closed_at,provider_root) VALUES('{OLD}','{ORG}','{OWNER}','{PARENT}','ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8','Original isolated continuation',{literal(OLD_DOCUMENT)},'{h(OLD_DOCUMENT)}','[]','{h('[]')}',clock_timestamp()-interval '22 minutes',clock_timestamp()-interval '20 minutes','{kind}',{dispatch},{reserved},clock_timestamp(),'{DEVICE}'); INSERT INTO turnkey_oneoff_events(attempt_id,event,evidence_sha256) VALUES('{OLD}','{kind}',repeat('3',64));",db)
        before=original_digest(db)
        sql(migrations[-1].read_text(),db)
        assert original_digest(db)==before
        facts.append({'check':'migration_preserves_original_'+kind+'_history','status':'PASS'})
        return before
    def denied(label,query,db):
        p=sql(query,db,check=False)
        assert p.returncode!=0,'unsafe operation accepted: '+label
        facts.append({'check':label,'status':'PASS_DENIED'})
    def pair(query,db,alternative=None):
        with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
            return list(pool.map(lambda statement:sql(statement,db,check=False),[query,alternative or query]))
    try:
        command(['docker','image','inspect',PG])
        env={**os.environ,'POSTGRES_PASSWORD':secrets.token_hex(32)}
        command(['docker','run','--pull=never','-d','--name',name,'--network','none','--label','azums.test=continuation-storage','--memory','1g','--cpus','1','--pids-limit','128','--read-only','--tmpfs','/var/lib/postgresql/data:rw,nosuid,size=2147483648','--tmpfs','/var/run/postgresql:rw,size=4m','--tmpfs','/tmp:rw,size=16m','-e','POSTGRES_PASSWORD','-e','POSTGRES_USER='+user,'-e','POSTGRES_DB='+user,PG],env=env);created=True
        ready_until=min(deadline,time.monotonic()+90)
        while time.monotonic()<ready_until:
            try:p=command(['docker','exec',name,'pg_isready','-U',user,'-d',user],check=False,timeout=15)
            except subprocess.TimeoutExpired:continue
            if p.returncode==0:break
            time.sleep(.3)
        else:raise RuntimeError('isolated database not ready')
        sql('\n'.join(p.read_text() for p in migrations[:-1]))
        cases={'ct_expired':seed('ct_expired','expired'),'ct_unknown':seed('ct_unknown','unknown')}
        good=proof()
        for field,value in [('complete_activity_inventory',False),('complete_child_inventory',False),('credential_lookup_empty',False),('original_intent_sha256','f'*64),('provider_parent',str(uuid.UUID(int=99))),('after_sha256','f'*64),('observed_epoch',good['observed_epoch']-61),('observed_epoch',good['observed_epoch']+60),('matching_creation_count',None)]:
            bad=dict(good);bad[field]=value
            denied('invalid_'+field+'_'+str(value)[:12],approval(bad),'ct_expired')
        denied('wrong_owner',approval(good).replace(OWNER,str(uuid.UUID(int=100))),'ct_expired')
        denied('wrong_tenant',approval(good).replace(ORG,str(uuid.UUID(int=101))),'ct_expired')
        denied('expired_founder_scope',approval(good).replace('+300','-1'),'ct_expired')
        denied('unknown_plus_absence_is_not_no_effect',approval(proof()),'ct_unknown')
        denied('unreserved_with_contradictory_activity_status',approval(proof(activity_status='ACTIVITY_STATUS_PENDING')),'ct_expired')
        denied('unreserved_with_result_metadata',approval(proof(activity_has_no_result=False)),'ct_expired')
        denied('reserved_with_unreserved_assertion',approval(proof('provider_rejected_before_execution',original_dispatch_not_reserved=True),'provider_rejected_before_execution'),'ct_unknown')
        for status_value in ['ACTIVITY_STATUS_PENDING','ACTIVITY_STATUS_FAILED','ACTIVITY_STATUS_COMPLETED']:
            denied('reserved_'+status_value,approval(proof('provider_rejected_before_execution',activity_status=status_value),'provider_rejected_before_execution'),'ct_unknown')
        rejected=proof('provider_rejected_before_execution')
        sql(approval(rejected,'provider_rejected_before_execution'),'ct_unknown')
        facts.append({'check':'exact_terminal_rejection_metadata_admitted_only_after_evidence_gate','status':'PASS_LOCAL_FIXTURE_ONLY'})
        good=proof()
        competing=approval(good).replace(AUTH,str(uuid.UUID(int=142))).replace(CANDIDATE,str(uuid.UUID(int=143))).replace(SCOPE,'6'*64)
        results=pair(approval(good),'ct_expired',competing)
        assert sum(p.returncode==0 for p in results)==1
        AUTH,CANDIDATE,SCOPE=sql("SELECT id||'|'||candidate_id||'|'||manual_scope_sha256 FROM turnkey_continuation_approvals;",'ct_expired').stdout.decode().strip().split('|')
        facts.append({'check':'distinct_concurrent_continuation_approvals_admit_one_workspace_candidate','status':'PASS'})
        allowed=f"SELECT turnkey_continuation_enrollment_allowed('{AUTH}','{CANDIDATE}','{ORG}','{OWNER}','{PARENT}','{SCOPE}');"
        assert sql(allowed,'ct_expired').stdout.strip()==b't'
        assert sql(allowed.replace(SCOPE,'f'*64),'ct_expired').stdout.strip()==b'f'
        enrollment=f"INSERT INTO native_wallet_enrollments(id,organization_id,created_by,environment,customer_reference,idempotency_hash,request_sha256,challenge,expected_origin,state,credential_id,attestation_sha256,attestation_cipher,manual_attempt_id,manual_parent,manual_scope_sha256,expires_at) VALUES('{ENROLL}','{ORG}','{OWNER}','staging','reviewed-continuation',repeat('4',64),repeat('5',64),'synthetic','https://staging.getazums.com','awaiting_manual_approval','synthetic-public-credential','{REG}',decode('01','hex'),'{CANDIDATE}','{PARENT}','{SCOPE}',clock_timestamp()+interval '4 minutes');"
        competing=enrollment.replace(ENROLL,str(uuid.UUID(int=144))).replace('reviewed-continuation','competing-continuation').replace("repeat('4',64)","repeat('7',64)").replace("repeat('5',64)","repeat('8',64)").replace('synthetic-public-credential','other-public-credential').replace(REG,'9'*64)
        results=pair(enrollment,'ct_expired',competing);assert sum(p.returncode==0 for p in results)==1
        REG=sql(f"SELECT attestation_sha256 FROM native_wallet_enrollments WHERE manual_attempt_id='{CANDIDATE}';",'ct_expired').stdout.decode().strip()
        facts.append({'check':'distinct_concurrent_customer_enrollments_admit_one_manual_candidate','status':'PASS'})
        final_doc=proof();final_text=json.dumps(final_doc,separators=(',',':'),sort_keys=True)
        intent=f"INSERT INTO turnkey_continuation_intents(candidate_id,continuation_id,intent_sha256,registration_sha256,founder_approval_sha256,evidence_document,evidence_sha256,issued_epoch,expires_epoch) VALUES('{CANDIDATE}','{AUTH}','{h(NEW_DOCUMENT)}','{REG}',repeat('e',64),{literal(final_text)},'{h(final_text)}',floor(extract(epoch FROM clock_timestamp()))-1,floor(extract(epoch FROM clock_timestamp()))+180);"
        creation=f"INSERT INTO turnkey_oneoff_creations(id,organization_id,owner_id,provider_parent,activity_type,child_name,intent_document,intent_sha256,before_child_ids,before_sha256,expires_at,provider_root) VALUES('{CANDIDATE}','{ORG}','{OWNER}','{PARENT}','ACTIVITY_TYPE_CREATE_SUB_ORGANIZATION_V8','Reviewed isolated continuation',{literal(NEW_DOCUMENT)},'{h(NEW_DOCUMENT)}','[]','{h('[]')}',clock_timestamp()+interval '2 minutes','{DEVICE}');"
        denied('cannot_arm_without_fresh_exact_intent_approval',creation,'ct_expired')
        denied('cannot_reuse_enrollment_approval_for_creation',intent.replace("repeat('e',64)","repeat('a',64)"),'ct_expired')
        denied('changed_customer_registration',intent.replace(REG,'f'*64),'ct_expired')
        sql(intent,'ct_expired')
        denied('changed_frozen_intent_body',creation.replace(NEW_DOCUMENT,NEW_DOCUMENT+' '),'ct_expired')
        competing=creation.replace(CANDIDATE,str(uuid.UUID(int=145)))
        results=pair(creation,'ct_expired',competing);assert sum(p.returncode==0 for p in results)==1
        denied('exact_candidate_cannot_be_armed_twice',creation,'ct_expired')
        facts.append({'check':'concurrent_arming_rejects_unapproved_distinct_candidate','status':'PASS'})
        status_source=(ROOT/'crates/identity/src/provider_oneoff.rs').read_text()
        status_sql=re.search(r'async fn print_status\(.*?query_scalar\(r#"(.*?)"#\)',status_source,re.S).group(1)
        wire=json.loads(sql(status_sql.replace('$1',literal(CANDIDATE))+';','ct_expired').stdout)
        c=wire['continuation']
        assert wire['dispatch_eligible'] is True and wire['intent_sha256']==h(NEW_DOCUMENT)
        assert (c['authorization_id'],c['predecessor_id'],c['candidate_id'],c['registration_sha256'])==(AUTH,OLD,CANDIDATE,REG)
        assert c['predecessor_closed'] is True and c['original_dispatch_attempts']==0
        assert c['original_activity_id'] is None and c['original_activity_status']=='not_submitted'
        assert all(c[k] is True for k in ['complete_activity_inventory','complete_child_inventory','credential_lookup_empty'])
        assert c['scope_approval_sha256']!=c['intent_approval_sha256'] and c['intent_sha256']==wire['intent_sha256']
        assert all(isinstance(c[k],int) for k in ['scope_expires_epoch','intent_expires_epoch'])
        facts.append({'check':'actual_rust_status_sql_exports_bound_browser_continuation_metadata','status':'PASS'})
        sql('CREATE ROLE continuation_runtime NOLOGIN;','ct_expired')
        for table in ['turnkey_continuation_approvals','turnkey_continuation_intents']:
            for privilege in ['SELECT','INSERT','UPDATE','DELETE','TRUNCATE']:
                assert sql(f"SELECT has_table_privilege('continuation_runtime','{table}','{privilege}');",'ct_expired').stdout.strip()==b'f'
        facts.append({'check':'ordinary_new_runtime_role_has_no_operator_continuation_table_privileges','status':'PASS_DEFAULT_GRANTS_ONLY'})
        sql('INSERT INTO turnkey_oneoff_watchdog_ticks(id) VALUES(gen_random_uuid());','ct_expired')
        reserve=f"UPDATE turnkey_oneoff_creations SET state='reserved',dispatch_attempts=1,reserved_at=clock_timestamp() WHERE id='{CANDIDATE}' AND state='prepared' AND dispatch_attempts=0 AND closed_at IS NULL AND clock_timestamp()<expires_at AND turnkey_continuation_dispatch_allowed(id) RETURNING id;"
        results=pair(reserve,'ct_expired');assert all(p.returncode==0 for p in results) and sum(bool(p.stdout.strip()) for p in results)==1
        facts.append({'check':'concurrent_dispatch_reservations_consume_one','status':'PASS'})
        sql(f"UPDATE turnkey_oneoff_creations SET state='unknown',closed_at=clock_timestamp(),closure_sha256=intent_sha256 WHERE id='{CANDIDATE}';",'ct_expired')
        assert not sql(reserve,'ct_expired').stdout.strip()
        denied('unknown_candidate_cannot_reopen',f"UPDATE turnkey_oneoff_creations SET state='prepared',dispatch_attempts=0,reserved_at=NULL WHERE id='{CANDIDATE}';",'ct_expired')
        denied('no_third_attempt',creation.replace(CANDIDATE,str(uuid.UUID(int=199))),'ct_expired')
        for table,key in [('turnkey_continuation_approvals',f"id='{AUTH}'"),('turnkey_continuation_intents',f"candidate_id='{CANDIDATE}'")]:
            denied('retained_'+table,f'DELETE FROM {table} WHERE {key};','ct_expired')
        for db,before in cases.items():assert original_digest(db)==before
        assert all(sha(ROOT/n)==v for n,v in source_hashes.items())
        facts.append({'check':'all_original_guard_enrollment_event_rows_unchanged','status':'PASS'})
        status='PASS_LOCAL_CONTINUATION_STORAGE_AND_CONCURRENCY_ONLY'
    finally:
        if created:
            label=command(['docker','inspect','--format','{{index .Config.Labels "azums.test"}}',name]).stdout.decode().strip();assert label=='continuation-storage'
            command(['docker','stop','--time','5',name]);command(['docker','rm','-v',name])
        write(folder/'validation.json',{'status':status,'operator_sha256':sha(Path(__file__)),'migration_sha256':source_hashes,'facts':facts,'elapsed_seconds':round(time.monotonic()-begin,3),'provider_requests':0,'vps_used':False,'financial_operations':0,'wallets_created':0,'network':'none','source_records':'synthetic local fixtures only','limitation':'Direct local storage probes do not establish genuine provider proof, customer control or hosted wallet creation.'})
        print(json.dumps({'status':status,'result':str((folder/'validation.json').relative_to(ROOT))}),flush=True)


if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('base',type=Path);main(p.parse_args().base)
