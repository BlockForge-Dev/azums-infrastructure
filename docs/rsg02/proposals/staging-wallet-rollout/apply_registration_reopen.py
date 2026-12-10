"""Add the exact unsigned-registration restart to the isolated source only."""
import json,pathlib
import prepare_registration_reopen_source as gate

HERE=pathlib.Path(__file__).resolve().parent

def main():
    source=gate.SOURCE
    original=(source/'migrations/0069_unused_preparation_replacement.sql').read_text()
    start=original.index('CREATE OR REPLACE FUNCTION guard_turnkey_continuation_approval()')
    end=original.index('\nCREATE FUNCTION guard_turnkey_replacement_commit()',start)
    fn=original[start:end]
    old='DECLARE g turnkey_oneoff_creations; a turnkey_continuation_approvals; b turnkey_preparation_abandonments;'
    assert fn.count(old)==1
    fn=fn.replace(old,old+' c turnkey_registration_reopens; e native_wallet_enrollments;')
    old=' IF EXISTS(SELECT 1 FROM turnkey_continuation_approvals WHERE organization_id=NEW.organization_id) THEN'
    assert fn.count(old)==1
    prefix=''' IF EXISTS(SELECT 1 FROM turnkey_registration_reopens WHERE replacement_approval_id=NEW.id) THEN
  SELECT * INTO STRICT c FROM turnkey_registration_reopens WHERE replacement_approval_id=NEW.id;
  SELECT * INTO STRICT a FROM turnkey_continuation_approvals WHERE id=c.prior_approval_id;
  SELECT * INTO STRICT e FROM native_wallet_enrollments WHERE id=c.prior_enrollment_id;
  IF NOT turnkey_unsigned_registration_expired(a,e)
   OR c.replacement_candidate_id<>NEW.candidate_id OR c.organization_id<>NEW.organization_id
   OR a.predecessor_id<>NEW.predecessor_id OR a.owner_id<>NEW.owner_id OR a.provider_parent<>NEW.provider_parent
   OR a.original_intent_sha256<>NEW.original_intent_sha256 OR NEW.founder_approval_sha256<>c.founder_approval_sha256
   OR NEW.founder_approval_sha256=a.founder_approval_sha256 OR NEW.manual_scope_sha256=a.manual_scope_sha256
   OR NEW.issued_epoch<a.expires_epoch
   OR EXISTS(SELECT 1 FROM turnkey_continuation_approvals x WHERE x.organization_id=a.organization_id
    AND x.id NOT IN('9b09c17c-2917-4a42-9f94-0e66b80e374a',a.id))
  THEN RAISE EXCEPTION 'only one exact expired unsigned registration restart'; END IF;
 ELSIF EXISTS(SELECT 1 FROM turnkey_continuation_approvals WHERE organization_id=NEW.organization_id) THEN'''
    fn=fn.replace(old,prefix)
    migration=(HERE/'registration_reopen_header.sql').read_text()+'\n'+fn+'\n'+(HERE/'registration_reopen_footer.sql').read_text()
    target=source/'migrations/0070_unsigned_registration_reopen.sql';assert not target.exists();target.write_text(migration,encoding='utf-8',newline='\n')
    template=(source/'crates/identity/src/wallet_continuation/preparation_replacement.rs').read_text()
    rust=template.replace('9b09c17c-2917-4a42-9f94-0e66b80e374a','966e19b6-b420-4176-8bb7-eec2c8409635').replace('ca25da64-0a28-4d4c-91d6-fcd2b32d3670','17ef648e-f797-4556-b96f-25e988862b78')
    rust=rust.replace('AZUMS_UNUSED_PREPARATION_REPLACEMENT_ENABLED','AZUMS_UNSIGNED_REGISTRATION_REOPEN_ENABLED').replace('abandonment_id','restart_id')
    old='SELECT coalesce((SELECT turnkey_unused_preparation(a) FROM turnkey_continuation_approvals a WHERE a.id=$1),false) AND NOT EXISTS(SELECT 1 FROM turnkey_preparation_abandonments)'
    assert rust.count(old)==1
    rust=rust.replace(old,"SELECT coalesce((SELECT turnkey_unsigned_registration_expired(a,e) FROM turnkey_continuation_approvals a JOIN native_wallet_enrollments e ON e.id='c0337663-6346-4a2d-8739-2fe73091302d' WHERE a.id=$1),false) AND NOT EXISTS(SELECT 1 FROM turnkey_registration_reopens)")
    needle='    db::query("INSERT INTO turnkey_preparation_abandonments'
    assert rust.count(needle)==1
    extra='''    let enrollment_sha: String = db::query_scalar("SELECT encode(sha256(convert_to(to_jsonb(e)::text,'UTF8')),'hex') FROM native_wallet_enrollments e WHERE id='c0337663-6346-4a2d-8739-2fe73091302d'")
        .fetch_one(&mut *tx).await.map_err(|_|"original unsigned enrollment unavailable")?;
'''
    rust=rust.replace(needle,extra+needle)
    old='INSERT INTO turnkey_preparation_abandonments(id,prior_approval_id,prior_candidate_id,organization_id,replacement_approval_id,replacement_candidate_id,founder_approval_sha256,prior_approval_sha256,original_guard_sha256,closure_document,closure_sha256) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)'
    new="INSERT INTO turnkey_registration_reopens(id,prior_approval_id,prior_candidate_id,prior_enrollment_id,organization_id,replacement_approval_id,replacement_candidate_id,founder_approval_sha256,prior_approval_sha256,prior_enrollment_sha256,original_guard_sha256,closure_document,closure_sha256) VALUES($1,$2,$3,'c0337663-6346-4a2d-8739-2fe73091302d',$4,$5,$6,$7,$8,$9,$10,$11,$12)"
    assert rust.count(old)==1;rust=rust.replace(old,new)
    assert rust.count('.bind(old_sha).bind(guard_sha)')==1;rust=rust.replace('.bind(old_sha).bind(guard_sha)','.bind(old_sha).bind(enrollment_sha).bind(guard_sha)')
    rust=rust.replace('unused_preparation_replaced_not_armed','unsigned_registration_reopened_not_armed')
    rust=rust.replace('//! Private, case-bound repair for unused preparation; no provider submit method.','//! Private, case-bound expired unsigned registration restart; no provider submit method.')
    target=source/'crates/identity/src/wallet_continuation/registration_reopen.rs';assert not target.exists();target.write_text(rust,encoding='utf-8',newline='\n')
    path=source/'crates/identity/src/wallet_continuation.rs';text=path.read_text()
    assert 'mod registration_reopen;' not in text
    text+='\nmod registration_reopen;\npub(super) async fn reopen_registration(pool: &PgPool, config: &Config, path: &Path) -> std::result::Result<(), &\'static str> { registration_reopen::authorize(pool, config, path).await }\n'
    path.write_text(text,encoding='utf-8',newline='\n')
    path=source/'crates/identity/src/provider_oneoff.rs';text=path.read_text();needle='        Some("continuation-replace-preparation")'
    assert text.count(needle)==1
    text=text.replace(needle,'        Some("continuation-reopen-registration") if args.len() == 2 => {\n            super::wallet_continuation::reopen_registration(pool, config, Path::new(&args[1])).await\n        }\n'+needle)
    path.write_text(text,encoding='utf-8',newline='\n')
    path=source/'infra/rsg02/staging-database-roles.grants.sql';text=path.read_text();assert 'turnkey_registration_reopens' not in text
    # The existing grant file leaves its transaction open for runtime allowlist grants.
    text+='\nGRANT SELECT ON public.turnkey_registration_reopens TO azums_staging_runtime,azums_staging_wallet_operator;\nGRANT INSERT ON public.turnkey_registration_reopens TO azums_staging_wallet_operator;\n'
    path.write_text(text,encoding='utf-8',newline='\n')
    print(json.dumps({'status':'PASS_ISOLATED_UNSIGNED_REGISTRATION_REOPEN_APPLIED','provider_queries':0,'staging_changed':False}))

if __name__=='__main__':main()
