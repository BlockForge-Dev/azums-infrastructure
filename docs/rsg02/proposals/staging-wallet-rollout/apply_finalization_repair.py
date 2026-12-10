"""Apply only the reviewed local accepted-registration handoff repair."""
import pathlib
import re
import shutil
import prepare_finalization_source as prep

HERE = pathlib.Path(__file__).resolve().parent
SOURCE = prep.SOURCE


def replace(path, old, new, count=1):
    text = path.read_text()
    assert text.count(old) == count, (str(path), old[:60], text.count(old))
    path.write_text(text.replace(old, new), encoding='utf-8', newline='\n')


def function(file, name):
    text = (SOURCE / 'migrations' / file).read_text()
    pattern = r'CREATE(?: OR REPLACE)? FUNCTION ' + re.escape(name) + r'\(.*?\$\$;'
    found = re.findall(pattern, text, re.S)
    assert len(found) == 1, name
    return found[0].replace('CREATE FUNCTION ', 'CREATE OR REPLACE FUNCTION ', 1)


def main():
    assert prep.helper.fingerprint(prep.previous.manifest()) == '73d76a5a0ffb1470521328148f0517baa9bb532e5a6c2e12f289c2deade597e8'
    target = SOURCE / 'migrations/0071_accepted_registration_finalization.sql'
    assert not target.exists()
    intent = function('0067_manual_wallet_continuations.sql', 'guard_turnkey_continuation_intent')
    intent = intent.replace('NEW.expires_epoch>a.expires_epoch', "(NOT NEW.accepted_registration_finalization AND NEW.expires_epoch>a.expires_epoch)")
    old = "AND e.state='awaiting_manual_approval' AND e.dispatch_attempts=0\n       AND e.attestation_sha256=NEW.registration_sha256 AND e.expires_at>clock_timestamp()"
    new = """AND e.dispatch_attempts=0 AND e.attestation_sha256=NEW.registration_sha256
       AND ((NOT NEW.accepted_registration_finalization AND e.state='awaiting_manual_approval' AND e.expires_at>clock_timestamp())
         OR (NEW.accepted_registration_finalization AND e.state IN ('awaiting_manual_approval','expired')
           AND e.expires_at<=to_timestamp(NEW.issued_epoch) AND e.provider_suborganization IS NULL
           AND e.provider_wallet IS NULL AND e.provider_customer_root IS NULL AND e.provider_activity IS NULL
           AND turnkey_finalization_intent_matches(e,NEW)))"""
    assert intent.count(old) == 1
    intent = intent.replace(old, new)
    creation = function('0067_manual_wallet_continuations.sql', 'guard_turnkey_oneoff_insertion')
    creation = creation.replace("LEAST(to_timestamp(a.expires_epoch),to_timestamp(i.expires_epoch),NEW.armed_at+interval '15 minutes')",
                                "LEAST(to_timestamp(CASE WHEN i.accepted_registration_finalization THEN i.expires_epoch ELSE a.expires_epoch END),to_timestamp(i.expires_epoch),NEW.armed_at+interval '15 minutes')")
    old = "AND e.manual_scope_sha256=a.manual_scope_sha256 AND e.state='awaiting_manual_approval'\n      AND e.dispatch_attempts=0 AND e.expires_at>=NEW.expires_at"
    new = """AND e.manual_scope_sha256=a.manual_scope_sha256 AND e.dispatch_attempts=0
      AND ((NOT i.accepted_registration_finalization AND e.state='awaiting_manual_approval' AND e.expires_at>=NEW.expires_at)
        OR (i.accepted_registration_finalization AND e.state IN ('awaiting_manual_approval','expired')
          AND e.provider_suborganization IS NULL AND e.provider_wallet IS NULL AND e.provider_customer_root IS NULL
          AND e.provider_activity IS NULL AND turnkey_finalization_intent_matches(e,i)))"""
    assert creation.count(old) == 1
    creation = creation.replace(old, new)
    dispatch = """CREATE OR REPLACE FUNCTION turnkey_continuation_dispatch_allowed(candidate uuid)
RETURNS boolean LANGUAGE sql VOLATILE AS $$
 SELECT turnkey_preparation_candidate_usable(candidate) AND
 (turnkey_continuation_dispatch_allowed_before_replacement(candidate) OR EXISTS(
  SELECT 1 FROM turnkey_continuation_intents i JOIN turnkey_oneoff_creations g ON g.id=i.candidate_id
  JOIN native_wallet_enrollments e ON e.manual_attempt_id=g.id AND e.organization_id=g.organization_id AND e.created_by=g.owner_id
  WHERE i.candidate_id=candidate AND i.intent_sha256=g.intent_sha256 AND e.manual_parent=g.provider_parent
   AND turnkey_finalization_registration_ready(e) AND turnkey_finalization_intent_matches(e,i)
   AND g.armed_at>=to_timestamp(i.issued_epoch) AND g.expires_at<=to_timestamp(i.expires_epoch)
   AND g.expires_at>clock_timestamp()
   AND NOT EXISTS(SELECT 1 FROM turnkey_oneoff_resolutions r WHERE r.organization_id=g.organization_id)
   AND NOT EXISTS(SELECT 1 FROM native_wallet_accounts w WHERE w.organization_id=g.organization_id)));
$$;"""
    resolution = function('0039_manual_wallet_handoff.sql', 'turnkey_oneoff_resolution_binding')
    old = "AND g.state IN ('reserved','unknown') AND e.id=NEW.enrollment_id AND e.state='awaiting_manual_approval'"
    new = """AND g.state IN ('reserved','unknown') AND e.id=NEW.enrollment_id
    AND (e.state='awaiting_manual_approval' OR (e.state='expired' AND EXISTS(
      SELECT 1 FROM turnkey_continuation_intents i WHERE i.candidate_id=g.id AND i.intent_sha256=g.intent_sha256
       AND turnkey_finalization_intent_matches(e,i) AND g.armed_at>=to_timestamp(i.issued_epoch)
       AND g.expires_at<=to_timestamp(i.expires_epoch) AND g.reserved_at>=g.armed_at AND g.reserved_at<g.expires_at)))"""
    assert resolution.count(old) == 1
    resolution = resolution.replace(old, new)
    enrollment = function('0039_manual_wallet_handoff.sql', 'native_enrollment_guard')
    old = "OLD.state='connected' AND NEW.state='quarantined')"
    new = "OLD.state='connected' AND NEW.state='quarantined' OR\n   OLD.state='expired' AND NEW.state='connected' AND turnkey_finalization_resolution_ready(OLD))"
    assert enrollment.count(old) == 1
    enrollment = enrollment.replace(old, new)
    sql = (HERE / 'finalization_registration.sql').read_text() + '\n\n' + '\n\n'.join([intent, creation, dispatch, resolution, enrollment]) + '\n'
    target.write_text(sql, encoding='utf-8', newline='\n')
    identity = SOURCE / 'crates/identity/src'
    shutil.copyfile(HERE / 'finalization.rs', identity / 'wallet_continuation/finalization.rs')
    module = identity / 'wallet_continuation.rs'
    replace(module, '    expires_epoch: u64,\n}\npub(super) struct PreparedIntent',
            '    expires_epoch: u64,\n    #[serde(default)]\n    accepted_registration_finalization: bool,\n}\npub(super) struct PreparedIntent')
    replace(module, 'mod preparation_replacement;', 'mod finalization;\nmod preparation_replacement;')
    replace(module, 'founder_approval_sha256,evidence_document,evidence_sha256,issued_epoch,expires_epoch) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9)',
            'founder_approval_sha256,evidence_document,evidence_sha256,issued_epoch,expires_epoch,accepted_registration_finalization) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)')
    replace(module, '.bind(self.a.expires_epoch as i64).execute(conn)',
            '.bind(self.a.expires_epoch as i64).bind(self.a.accepted_registration_finalization).execute(conn)')
    replace(module, '|| a.expires_epoch > expires as u64',
            '|| (!a.accepted_registration_finalization && a.expires_epoch > expires as u64)')
    replace(module, '    let reused:bool=db::query_scalar(',
            '    if a.accepted_registration_finalization {\n        finalization::validate(pool,config,&a,expires as u64).await?;\n    }\n    let reused:bool=db::query_scalar(')
    oneoff = identity / 'provider_oneoff.rs'
    replace(oneoff, "AND state='awaiting_manual_approval' AND dispatch_attempts=0 AND attestation_sha256=$4 AND expected_origin='https://staging.getazums.com' AND expires_at>clock_timestamp() AND manual_attempt_id=$5 AND manual_parent=$6)",
            "AND dispatch_attempts=0 AND attestation_sha256=$4 AND expected_origin='https://staging.getazums.com' AND manual_attempt_id=$5 AND manual_parent=$6 AND ((state='awaiting_manual_approval' AND expires_at>clock_timestamp()) OR (state IN ('awaiting_manual_approval','expired') AND turnkey_accepted_registration(native_wallet_enrollments) AND provider_suborganization IS NULL AND provider_wallet IS NULL AND provider_customer_root IS NULL AND provider_activity IS NULL)))")
    replace(oneoff, "AND e.state='awaiting_manual_approval' AND e.dispatch_attempts=0 AND e.expires_at>clock_timestamp())",
            "AND e.dispatch_attempts=0 AND ((e.state='awaiting_manual_approval' AND e.expires_at>clock_timestamp()) OR turnkey_finalization_registration_ready(e)))")
    replace(oneoff, "LEAST(clock_timestamp()+interval '15 minutes',expires_at,COALESCE(to_timestamp($12::bigint),expires_at))",
            "LEAST(clock_timestamp()+interval '15 minutes',CASE WHEN EXISTS(SELECT 1 FROM turnkey_continuation_intents i WHERE i.candidate_id=$1 AND turnkey_finalization_intent_matches(native_wallet_enrollments,i)) THEN to_timestamp($12::bigint) ELSE expires_at END,COALESCE(to_timestamp($12::bigint),expires_at))")
    replace(oneoff, "FROM native_wallet_enrollments WHERE id=$10 AND expires_at>clock_timestamp()",
            "FROM native_wallet_enrollments WHERE id=$10 AND (expires_at>clock_timestamp() OR turnkey_finalization_registration_ready(native_wallet_enrollments))")
    replace(oneoff, "'intent_sha256',i.intent_sha256,'scope_expires_epoch',a.expires_epoch,'intent_expires_epoch',i.expires_epoch",
            "'intent_sha256',i.intent_sha256,'scope_expires_epoch',a.expires_epoch,'intent_expires_epoch',i.expires_epoch,\n        'accepted_registration_finalization',i.accepted_registration_finalization,'finalization_issued_epoch',i.issued_epoch,\n        'finalization_expires_epoch',i.expires_epoch,'finalization_original_scope_expired',i.issued_epoch>=a.expires_epoch")
    reconciliation = identity / 'manual_reconciliation.rs'
    replace(reconciliation, "AND e.state='awaiting_manual_approval'\")",
            "AND (e.state='awaiting_manual_approval' OR (e.state='expired' AND EXISTS(SELECT 1 FROM turnkey_continuation_intents i WHERE i.candidate_id=g.id AND i.intent_sha256=g.intent_sha256 AND turnkey_finalization_intent_matches(e,i) AND g.armed_at>=to_timestamp(i.issued_epoch) AND g.expires_at<=to_timestamp(i.expires_epoch) AND g.reserved_at>=g.armed_at AND g.reserved_at<g.expires_at)))\")")
    wallets = identity / 'native_wallets.rs'
    old = "db::query(\"UPDATE native_wallet_enrollments SET state='connected',provider_suborganization=$3,provider_wallet=$4,provider_customer_root=$5,last_code=$6,updated_at=now() WHERE organization_id=$1 AND id=$2 AND state IN ('dispatching','unknown_outcome','connected','awaiting_manual_approval')\").bind(org).bind(id).bind(child).bind(wallet).bind(root).bind(if manual_resolution.is_some(){\"customer_root_and_manual_device_approval_verified\"}else{\"customer_root_and_platform_denials_verified\"}).execute(&mut *tx).await?;"
    new = "let connected=db::query(\"UPDATE native_wallet_enrollments SET state='connected',provider_suborganization=$3,provider_wallet=$4,provider_customer_root=$5,last_code=$6,updated_at=now() WHERE organization_id=$1 AND id=$2 AND (state IN ('dispatching','unknown_outcome','connected','awaiting_manual_approval') OR (state='expired' AND $7 AND turnkey_finalization_resolution_ready(native_wallet_enrollments)))\").bind(org).bind(id).bind(child).bind(wallet).bind(root).bind(if manual_resolution.is_some(){\"customer_root_and_manual_device_approval_verified\"}else{\"customer_root_and_platform_denials_verified\"}).bind(manual_resolution.is_some()).execute(&mut *tx).await?.rows_affected();\n    if connected!=1 {return Err(conflict(\"original verified wallet connection is unavailable\"));}"
    replace(wallets, old, new)
    platform = SOURCE / 'crates/platform/src/lib.rs'
    replace(platform, '        ]),\n        ..Migrator::DEFAULT', '''            Migration::new(
                71,
                Cow::Borrowed("separate accepted registration finalization window"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!("../../../migrations/0071_accepted_registration_finalization.sql")),
                false,
            ),
        ]),
        ..Migrator::DEFAULT''')
    replace(SOURCE / 'crates/platform/src/database.rs', '        "turnkey_preparation_abandonments",',
            '        "turnkey_preparation_abandonments",\n        "turnkey_registration_reopens",')
    grants = SOURCE / 'infra/rsg02/staging-database-roles.grants.sql'
    replace(grants, 'all 70 migrations', 'all 71 migrations')
    replace(grants, '<>70', '<>71', 2)
    with grants.open('a', encoding='utf-8') as out:
        out.write('\n-- Only the acceptance predicate metadata, never audit details.\nGRANT SELECT(organization_id,actor_id,action,object_id,created_at) ON public.iam_audit TO azums_staging_wallet_operator;\n')
    checker = SOURCE / 'tools/check_database_authority.py'
    text = checker.read_text().replace('len(migrations)==70', 'len(migrations)==71').replace("==b'70'", "==b'71'").replace('WHERE version=70', 'WHERE version=71')
    checker.write_text(text, encoding='utf-8', newline='\n')
    print('APPLIED_LOCAL_FINALIZATION_REPAIR_NO_EXTERNAL_ACTION', flush=True)


if __name__ == '__main__':
    main()
