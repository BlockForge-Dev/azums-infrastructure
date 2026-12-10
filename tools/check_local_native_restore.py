"""Restore only a validated disposable commercial QA database, without networking.

No staging/VPS/database URL or provider credential is accepted. The backup stays
inside the original private QA folder. This is local recovery evidence only.
"""
from pathlib import Path
import argparse
import hashlib
import json
import re
import subprocess
import time
import uuid

ROOT = Path(__file__).resolve().parents[1]
USER = "azums_commercial_qa"


def command(args, **kwargs):
    return subprocess.run(args, check=True, **kwargs)


def sql(container, statement):
    result = command(["docker", "exec", container, "psql", "-X", "-q", "-v", "ON_ERROR_STOP=1", "-U", USER,
                      "-d", USER, "-At", "-c", statement], capture_output=True, text=True)
    return result.stdout.strip()


def snapshot(container):
    # One local connection: all row content remains inside PostgreSQL. Only
    # counts/digests leave it. The temporary helper is outside public schema.
    result = json.loads(sql(container, r'''
        CREATE TEMP TABLE azums_restore_facts(name text,row_count bigint,digest text);
        DO $body$ DECLARE n text; BEGIN
          FOR n IN SELECT tablename FROM pg_tables WHERE schemaname='public' ORDER BY tablename LOOP
            EXECUTE format($query$
              INSERT INTO pg_temp.azums_restore_facts
              SELECT %L,count(*),encode(sha256(convert_to(COALESCE(
                string_agg(to_jsonb(t)::text,E'\n' ORDER BY to_jsonb(t)::text COLLATE "C"),''),'UTF8')),'hex')
              FROM public.%I t
            $query$,n,n);
          END LOOP;
        END $body$;
        SELECT coalesce(json_object_agg(name,json_build_object('rows',row_count,'sha256',digest)),'{}'::json)
        FROM pg_temp.azums_restore_facts;
    '''))
    sequences = sql(container, "SELECT coalesce(json_agg(row_to_json(s) ORDER BY sequencename),'[]'::json) FROM (SELECT sequencename,last_value FROM pg_sequences WHERE schemaname='public') s")
    return {"tables": result, "sequences_sha256": hashlib.sha256(sequences.encode()).hexdigest()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run", help="12-character validated local commercial QA run ID")
    args = parser.parse_args()
    assert re.fullmatch(r"[a-f0-9]{12}", args.run), "local QA run ID required"
    base = (ROOT / ".local/commercial-qa").resolve()
    folder = (base / args.run).resolve()
    assert folder.parent == base and folder.is_dir(), "validated private QA folder required"
    accepted = json.loads((folder / "validation.json").read_text(encoding="utf-8"))
    assert accepted["status"] == "PASS" and accepted["real_provider_requests"] == 0
    assert accepted["live_databases_touched"] is False
    source = "azums-commercial-qa-" + args.run
    local_started=time.perf_counter()
    label = command(["docker", "inspect", "--format", '{{index .Config.Labels "azums.test"}}', source], capture_output=True, text=True).stdout.strip()
    assert label == "commercial", "source must be the disposable financial test database"
    image = re.findall(r"^\s*image:\s*(postgres:\S+@sha256:[0-9a-f]{64})\s*$", (ROOT / "compose.yaml").read_text(encoding="utf-8"), re.MULTILINE)
    assert len(image) == 1
    evidence = folder / ("restore-" + uuid.uuid4().hex[:12])
    evidence.mkdir()
    target = "azums-local-restore-" + uuid.uuid4().hex[:12]
    started = False
    target_started = False
    try:
        command(["docker", "start", source], stdout=subprocess.DEVNULL)
        started = True
        for _ in range(100):
            if subprocess.run(["docker", "exec", source, "pg_isready", "-h", "127.0.0.1", "-U", USER, "-d", USER], capture_output=True).returncode == 0:
                break
            time.sleep(.3)
        else:
            raise RuntimeError("isolated source database did not start")
        before = snapshot(source)
        for table in ['native_base_code_reviews','native_base_smart_accounts','native_base_account_observations']:
            assert before['tables'][table]['rows']>0,'customer smart-account registration recovery coverage required'
        for table in ['native_cctp_workflows','native_cctp_closures','native_cctp_completions','native_cctp_source_archives']:
            assert before['tables'][table]['rows']>0,'cross-chain parent recovery coverage required'
        assert int(sql(source,"SELECT count(*) FROM native_cctp_reservations WHERE principal_held>0 AND unclosed_fees>0 AND NOT source_burned"))>0,'uncertain source burn must retain recovery liability'
        assert before["tables"]["native_wallet_ownership_proofs"]["rows"] > 0
        assert int(sql(source, "SELECT count(*) FROM native_transfers WHERE state='finalized_failed'")) > 0
        for table in ['commercial_native_usage_invoices','native_outcome_receipts','native_business_assertions','native_sweep_policies','native_sweep_proposals','native_transfer_fee_observations','native_transfer_fee_scheduling','native_compliance_cases','native_compliance_reviews']:
            assert before['tables'][table]['rows']>0,'current-source financial coverage required'
        backup = evidence / "private-financial-backup.dump"
        with backup.open("xb") as out:
            command(["docker", "exec", source, "pg_dump", "-U", USER, "-d", USER, "--format=custom", "--no-owner"], stdout=out, stderr=subprocess.PIPE)
        command(["docker", "run", "-d", "--name", target, "--network", "none", "--label", "azums.test=local-native-restore",
                 "-e", "POSTGRES_USER=" + USER, "-e", "POSTGRES_DB=" + USER, "-e", "POSTGRES_PASSWORD_FILE=/run/secrets/password",
                 "--mount", f'type=bind,source={folder / "password"},target=/run/secrets/password,readonly', image[0]], stdout=subprocess.DEVNULL)
        target_started = True
        for _ in range(100):
            if subprocess.run(["docker", "exec", target, "pg_isready", "-h", "127.0.0.1", "-U", USER, "-d", USER], capture_output=True).returncode == 0:
                break
            time.sleep(.3)
        else:
            raise RuntimeError("isolated restore database did not start")
        with backup.open("rb") as source_file:
            command(["docker", "exec", "-i", target, "pg_restore", "-U", USER, "-d", USER, "--no-owner", "--exit-on-error"], stdin=source_file, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
        after = snapshot(target)
        assert before == after, "restored authoritative table or sequence state differs"
        # Check protections in the recovered database, not just the dump checksum.
        signing_present = 'native_cctp_event_archives' in before['tables']
        tampering = [
            ("DELETE FROM native_base_code_reviews", [b'native financial identity and evidence are immutable']),
            ("DELETE FROM native_base_smart_accounts", [b'native financial identity and evidence are immutable']),
            ("DELETE FROM native_base_account_observations", [b'native financial identity and evidence are immutable']),
            ("UPDATE native_base_smart_accounts SET salt='1'", [b'native financial identity and evidence are immutable']),
            ("DELETE FROM native_cctp_source_archives", [b'native financial identity and evidence are immutable']),
            ("UPDATE native_cctp_source_archives SET archive_document=archive_document", [b'native financial identity and evidence are immutable']),
            ("DELETE FROM native_cctp_workflows", [b'native financial identity and evidence are immutable']),
            ("DELETE FROM native_cctp_closures", [b'native financial identity and evidence are immutable']),
            ("DELETE FROM native_cctp_completions", [b'native financial identity and evidence are immutable']),
            ("UPDATE native_cctp_workflows SET source_authorization_expires_at=source_authorization_expires_at+interval '1 minute'", [b'native financial identity and evidence are immutable']),
            ("UPDATE native_transfers SET cctp_workflow_id=NULL WHERE cctp_workflow_id IS NOT NULL", [b'original native intent cannot change']),
            ("INSERT INTO native_cctp_closures(organization_id,workflow_id,reason,created_by) SELECT organization_id,id,'closed_before_burn',created_by FROM native_cctp_reservations WHERE principal_held>0 AND unclosed_fees>0 AND NOT source_burned", [b'signed or uncertain cross-chain originals cannot release their parent']),
            ("DELETE FROM native_compliance_cases", [b'native financial identity and evidence are immutable']),
            ("UPDATE native_compliance_reviews SET disposition='held'", [b'native financial identity and evidence are immutable']),
            ("DELETE FROM native_transfer_fee_observations", [b'native financial identity and evidence are immutable']),
            ("UPDATE native_transfer_fee_scheduling SET state='pending' WHERE state='complete'", [b'original native fee evidence scheduling is retained']),
            ("DELETE FROM native_company_fee_approvals", [b'native financial identity and evidence are immutable']),
            ("DELETE FROM native_company_fee_customer_proofs", [b'native financial identity and evidence are immutable']),
            ("DELETE FROM native_gas_policies", [b'native financial identity and evidence are immutable']),
            ("UPDATE native_company_fee_reservations SET maximum_lamports=maximum_lamports+1", [b'original company fee admission cannot change']),
            ("UPDATE native_company_fee_reservations SET state='reserved',actual_lamports=NULL,closed_at=NULL WHERE state='consumed'", [b'closed company fee liability cannot reset']),
            ("DELETE FROM native_wallet_ownership_proofs", [b'native financial identity and evidence are immutable']),
            ("UPDATE native_transfers SET state='signed' WHERE state='finalized_failed'", [b'invalid native financial transition']),
            ("UPDATE turnkey_oneoff_creations SET dispatch_attempts=0 WHERE dispatch_attempts=1", [b'closed attempt cannot reopen', b'reserved attempt must close without retry']),
            ("DELETE FROM native_financial_events", [b'native financial identity and evidence are immutable']),
            ("DELETE FROM native_outcome_receipts", [b'native financial identity and evidence are immutable']),
            ("UPDATE native_business_assertions SET document='{}'", [b'native financial identity and evidence are immutable']),
            ("UPDATE commercial_native_usage_invoices SET state='paid'", [b'native financial identity and evidence are immutable']),
            ("UPDATE native_sweep_policies SET enabled=false", [b'native financial identity and evidence are immutable']),
            ("UPDATE native_sweep_proposals SET state='pending',transfer_id=NULL WHERE state='prepared'", [b'original sweep proposal cannot change']),
        ]
        preparation_present='native_cctp_preparations' in before['tables']
        restrictions_present='organization_restriction_history' in before['tables'] and before['tables']['organization_restriction_history']['rows']>0
        if restrictions_present:
            assert before['tables']['iam_staff_restriction_grants']['rows']>0
            tampering.extend([
                ("DELETE FROM organization_restriction_history",[b'native financial identity and evidence are immutable']),
                ("UPDATE iam_staff_restriction_grants SET granted=true WHERE NOT granted",[b'native financial identity and evidence are immutable']),
            ])
        if preparation_present:
            assert before['tables']['native_cctp_preparations']['rows']>=2
            tampering.extend([
                ("DELETE FROM native_cctp_preparations",[b'native financial identity and evidence are immutable']),
                ("UPDATE native_cctp_preparations SET destination_fee_risk_acknowledged=false",[b'native financial identity and evidence are immutable']),
            ])
        attestation_present='native_cctp_attestation_messages' in before['tables']
        mint_present='native_cctp_mint_preparations' in before['tables']
        if attestation_present:
            for table in ['native_cctp_attestation_messages','native_cctp_attestations','native_cctp_attestation_polling','native_cctp_attestation_attempts']:
                assert before['tables'][table]['rows']>0,'attestation recovery history required'
            tampering.extend([
                ("DELETE FROM native_cctp_attestation_messages",[b'native financial identity and evidence are immutable']),
                ("UPDATE native_cctp_attestations SET attestation_hex=attestation_hex",[b'native financial identity and evidence are immutable']),
                ("DELETE FROM native_cctp_attestation_attempts",[b'native financial identity and evidence are immutable']),
                ("DELETE FROM native_cctp_attestation_polling",[b'original attestation polling cannot be deleted']),
                ("UPDATE native_cctp_attestation_polling SET state='pending' WHERE state='verified'",[b'original attestation polling identity and accepted proof cannot reset']),
            ])
        if mint_present:
            assert before['tables']['native_cctp_mint_preparations']['rows']>0,'original destination preparation recovery required'
            tampering.extend([
                ("DELETE FROM native_cctp_mint_preparations",[b'native financial identity and evidence are immutable']),
                ("UPDATE native_cctp_mint_preparations SET complete_fee_estimate_raw=complete_fee_estimate_raw+1",[b'native financial identity and evidence are immutable']),
            ])
        base_present='native_base_paymaster_archives' in before['tables']
        if base_present:
            for table in ['native_base_gas_approvals','native_base_gas_policies','native_base_paymaster_requests','native_base_paymaster_quotes','native_base_paymaster_archives','native_base_paymaster_costs']:
                assert before['tables'][table]['rows']>0,'Base sponsored original recovery coverage required'
            assert int(sql(target,"SELECT count(*) FROM native_transfers WHERE base_smart_account_id IS NOT NULL AND state='finalized_failed'"))>0
            tampering.extend([
                ("DELETE FROM native_base_gas_approvals",[b'native financial identity and evidence are immutable']),
                ("DELETE FROM native_base_gas_policies",[b'native financial identity and evidence are immutable']),
                ("DELETE FROM native_base_paymaster_requests",[b'original Base sponsorship request cannot be deleted']),
                ("UPDATE native_base_paymaster_requests SET provider_attempts=0 WHERE provider_attempts=1",[b'original Base sponsorship request cannot reset or change']),
                ("UPDATE native_base_paymaster_requests SET paymaster_document='{}'",[b'original Base sponsorship request cannot reset or change']),
                ("DELETE FROM native_base_paymaster_quotes",[b'native financial identity and evidence are immutable']),
                ("DELETE FROM native_base_paymaster_archives",[b'native financial identity and evidence are immutable']),
                ("DELETE FROM native_base_paymaster_costs",[b'native financial identity and evidence are immutable']),
                ("UPDATE native_transfers SET base_smart_account_id=NULL WHERE base_smart_account_id IS NOT NULL",[b'original native intent cannot change']),
            ])
        if signing_present:
            assert before['tables']['native_cctp_event_archives']['rows'] >= 3
            assert before['tables']['native_cctp_customer_proofs']['rows'] >= 2
            tampering.extend([
                ("DELETE FROM native_cctp_event_archives", [b'native financial identity and evidence are immutable']),
                ("UPDATE native_cctp_event_archives SET archive_document=archive_document", [b'native financial identity and evidence are immutable']),
                ("DELETE FROM native_cctp_customer_proofs", [b'native financial identity and evidence are immutable']),
                ("UPDATE native_cctp_customer_proofs SET signature_cipher=signature_cipher", [b'native financial identity and evidence are immutable']),
            ])
        if 'native_local_screen_requests' in before['tables']:
            assert before['tables']['native_local_screen_requests']['rows']>=1
            assert before['tables']['native_local_screen_results']['rows']>=1
            tampering.extend([("DELETE FROM native_local_screen_requests",[b'native financial identity and evidence are immutable']),("DELETE FROM native_local_screen_results",[b'native financial identity and evidence are immutable']),("DELETE FROM native_local_test_asset_profiles",[b'native financial identity and evidence are immutable'])])
        for statement, expected in tampering:
            result = subprocess.run(["docker", "exec", target, "psql", "-X", "-v", "ON_ERROR_STOP=1", "-U", USER,
                                     "-d", USER, "-At", "-c", "BEGIN; " + statement + "; ROLLBACK;"], capture_output=True)
            assert result.returncode != 0, "recovered financial protection did not reject tampering"
            assert any(message in result.stderr for message in expected), "expected financial guard rejection, not an unrelated SQL failure"
        assert snapshot(target) == before, "recovered records changed during rejected tampering"
        archives=json.loads(sql(target,"SELECT coalesce(json_agg(json_build_object('context',json_build_object('environment',w.environment,'organization_id',w.organization_id,'workflow_id',w.id,'source_transfer_id',t.id,'source_network',w.source_network,'source_transaction_id',t.transaction_id),'source_document',a.source_document,'source_document_sha256',a.source_document_sha256,'archive_document',a.archive_document)),'[]'::json) FROM native_cctp_source_archives a JOIN native_cctp_workflows w ON w.organization_id=a.organization_id AND w.id=a.workflow_id JOIN native_transfers t ON t.organization_id=a.organization_id AND t.id=a.source_transfer_id"))
        archive_file=evidence/'isolated-recovered-source-archives.json'
        archive_file.write_text(json.dumps(archives),encoding='utf-8')
        command(['node',str(ROOT/'tools/check_local_cctp_archives.cjs'),str(archive_file)])
        signing_proof = None
        if signing_present:
            signing_rows=json.loads(sql(target,"SELECT coalesce(json_agg(json_build_object('context',json_build_object('environment',t.environment,'organization_id',a.organization_id,'workflow_id',a.workflow_id,'source_transfer_id',t.id,'unsigned_sha256',a.unsigned_sha256),'archive_document',a.archive_document,'plan_document',t.plan_document,'unsigned_hex',t.unsigned_hex,'customer_cipher_hex',encode(p.signature_cipher,'hex'),'customer_signature_sha256',p.customer_signature_sha256,'signature_cipher_hex',encode(t.signature_cipher,'hex'),'transaction_id',t.transaction_id)),'[]'::json) FROM native_cctp_event_archives a JOIN native_transfers t ON t.organization_id=a.organization_id AND t.id=a.source_transfer_id LEFT JOIN native_cctp_customer_proofs p ON p.organization_id=t.organization_id AND p.transfer_id=t.id"))
            signing_file=evidence/'isolated-recovered-signing.json'
            signing_file.write_text(json.dumps(signing_rows),encoding='utf-8')
            checked=command(['node',str(ROOT/'tools/check_local_cctp_signing.cjs'),str(signing_file)],capture_output=True,text=True)
            signing_proof=json.loads(checked.stdout)
            assert signing_proof['status']=='PASS'
        base_proof=None
        if base_present:
            base_rows=json.loads(sql(target,"SELECT json_agg(json_build_object('context',json_build_object('environment',t.environment,'organization_id',t.organization_id,'transfer_id',t.id,'user_operation_hash',t.transaction_id),'archive_document',a.document,'admission_archive',q.admission_archive,'plan_document',t.plan_document,'owner_document',r.owner_document,'customer_cipher_hex',encode(t.signature_cipher,'hex'),'user_operation_hash',a.user_operation_hash)) FROM native_base_paymaster_archives a JOIN native_transfers t ON t.organization_id=a.organization_id AND t.id=a.transfer_id JOIN native_base_paymaster_quotes q ON q.organization_id=a.organization_id AND q.transfer_id=a.transfer_id JOIN native_base_paymaster_requests r ON r.organization_id=q.organization_id AND r.id=q.request_id"))
            base_file=evidence/'isolated-recovered-base-archives.json'
            base_file.write_text(json.dumps(base_rows),encoding='utf-8')
            checked=command(['node',str(ROOT/'tools/check_local_base_archives.cjs'),str(base_file)],capture_output=True,text=True)
            base_proof=json.loads(checked.stdout)
            assert base_proof['status']=='PASS'
        cases=json.loads((folder/'native-receipts.json').read_text(encoding='utf-8'))
        assert len(cases)>=2
        local_file=folder/'local-funded-workflows.json'
        if local_file.is_file():
            local=json.loads(local_file.read_text(encoding='utf-8'));assert local['scope']=='ISOLATED_LOCAL_PROVIDER_SIMULATION'
            signed=local['receipt']['receipt'];doc=signed['document']
            cases.append({'response':{'receipt':signed},'trusted_issuer_key':signed['issuer_public_key'],'expected_organization_id':doc['organization_id'],'expected_source_kind':doc['source_kind'],'expected_source_id':doc['source_id'],'isolated_test_asset':True})

        for case in cases:
            receipt_id=case['response']['receipt']['document']['receipt_id']
            assert re.fullmatch(r'[a-f0-9-]{36}',receipt_id)
            document=sql(target,"SELECT document FROM native_outcome_receipts WHERE id='"+receipt_id+"'::uuid")
            recovered=evidence/('recovered-receipt-'+receipt_id+'.json')
            recovered.write_text(document,encoding='utf-8')
            verified=command(['node',str(ROOT/'tools/verify_native_receipt.cjs'),str(recovered),case['trusted_issuer_key'],case['expected_organization_id'],case['expected_source_kind'],case['expected_source_id']]+(['--allow-isolated-test-asset'] if case.get('isolated_test_asset') else []),capture_output=True,text=True)
            assert json.loads(verified.stdout)['status']=='PASS'
        report = {"status": "PASS", "scope": "ISOLATED_CURRENT_SOURCE_FINANCIAL_BACKUP_RESTORE",
                  "all_public_tables_and_sequences_identical": True, "table_count": len(before["tables"]),
                  "restored_network_mode": "none", "published_restore_ports": False,
                  "restored_ownership_proofs": before["tables"]["native_wallet_ownership_proofs"]["rows"],
                  "financial_and_creation_guards_retained": True, "backup_sha256": hashlib.sha256(backup.read_bytes()).hexdigest(),
                  "restored_company_receipts_independently_verified":len(cases),"restored_unsigned_sweep_and_proposed_billing_guards":True,
                  "provider_requests": 0, "vps_used": False, "production_recovery_certified": False,
                  "rto_or_rpo_certified": False, "snapshot": before}
        report['local_drill_elapsed_seconds']=round(time.perf_counter()-local_started,3)
        report['restored_cross_chain_parent_guards']=True
        report['restored_approved_staff_restrictions_and_revocation_history']=restrictions_present
        report['restored_smart_account_metadata_guards']=True
        report['restored_authenticated_source_archives']=len(archives)
        report['restored_original_cctp_signing_guards']=signing_present
        report['restored_cctp_source_destination_preparation_guards']=preparation_present
        report['restored_cctp_attestation_original_and_attempt_history_guards']=attestation_present
        report['restored_cctp_mint_preparation_guards']=mint_present
        report['genuine_circle_attestation_or_funded_mint_certified']=False
        report['restored_cctp_signing_verification']=signing_proof
        report['restored_base_sponsorship_journal_guards']=base_present
        report['restored_base_archive_authentication']=base_proof
        report['measurement_scope']='one_isolated_local_restore_not_a_production_reliability_claim'
        (evidence / "validation.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
        print(json.dumps({k: v for k, v in report.items() if k != "snapshot"}, indent=2))
        print("Private evidence: " + str(evidence.relative_to(ROOT)))
    finally:
        for container, active in [(target, target_started), (source, started)]:
            if active:
                subprocess.run(["docker", "stop", container], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=False)


if __name__ == "__main__":
    main()
