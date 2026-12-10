"""Seal this held rollout's actual evidence and prepare a new approval request."""
import datetime,hashlib,json,pathlib,shutil,subprocess,sys
import foundation_execute as f
ROOT=f.ROOT;BASE=f.BASE;HERE=f.HERE
def write(path,value):
    with path.open('x',encoding='utf-8') as stream:
        stream.write(value if isinstance(value,str) else json.dumps(value,indent=2)+'\n')
def main():
    assert f.fingerprint(f.sources())==f.adapter.SOURCE
    receipt=json.loads((BASE/'foundation-current-execution.json').read_text());run=ROOT/receipt['folder']
    reconciliation=json.loads((run/'reconciliation-result.json').read_text())
    assert reconciliation['status']=='PASS_READ_ONLY_RECONCILIATION' and reconciliation['live_state']=='UNCHANGED_SCHEMA_45_ALL_SERVICES_RUNNING'
    packet=ROOT/'evidence/reliability/RSG-02/2026-11-22/foundation-rollout-transport-held-3658a04bb63d'
    packet.mkdir()
    source_index=json.loads((f.adapter.PACKET/'index.json').read_text())
    assert all(f.sha(f.adapter.PACKET/name)==h for name,h in source_index.items())
    test=subprocess.run([sys.executable,'-W','error::ResourceWarning','-m','unittest','discover','-s',str(HERE),'-p','test_*.py'],capture_output=True,timeout=60)
    assert test.returncode==0
    write(packet/'local-rollout-tests.txt',(test.stdout+test.stderr).decode())
    inputs={}
    controls=[ROOT/'infra/rsg02/staging-database-roles.bootstrap.sql',ROOT/'infra/rsg02/staging-database-roles.grants.sql',ROOT/'infra/rsg02/staging-runtime-tables.sql',ROOT/'tools/rsg02_encrypted_backup.py',ROOT/'tools/check_local_native_restore.py']+list(HERE.glob('*.py'))
    for path in controls:inputs[path.relative_to(ROOT).as_posix()]=f.sha(path)
    manifest={'source_sha256':f.adapter.SOURCE,'image_manifest':f.clone.IMAGE,'foundation_packet_index_sha256':f.sha(f.adapter.PACKET/'index.json'),'controls':dict(sorted(inputs.items())),'external_actions_authorized':False,'provider_requests':0}
    manifest_path=ROOT/'docs/rsg02/foundation-continuation-inputs.json';write(manifest_path,manifest)
    manifest_sha=f.sha(manifest_path)
    request=f'''# Staging foundation continuation approval

The approved rollout stopped after its backup SSH connection failed. Its final
read-only session verified schema 45, all seven original staging services running,
and no operation directory on the VPS. The three-session allowance is consumed.
No backup, migration, role change, image upload or provider call succeeded.
The precise cause of the earlier broken pipe was not retained; it is not diagnosed.

This request authorizes one **new bounded foundation attempt**, not a retry of an
uncertain wallet creation. The old attempt receipts and original wallet hold remain.

Inputs SHA-256: `{manifest_sha}`

Application source: `{f.adapter.SOURCE}`.
Image manifest: `{f.clone.IMAGE}`.
Archive SHA-256: `3ae706df040e60ef3b2c152f0833241df9d8ef7cd9163d7a10cf01117d7a9c02`.
The exact SQL, service specification and base backup adapter remain unchanged.
The linked [control manifest](foundation-continuation-inputs.json) binds the
continuation controller, installation/quiescence scripts and 22 local tests.

## Requested actions and limits

At most **three new pinned SSH sessions / 45 minutes overall / 30 minutes API
maintenance**, expected additional provider cost **$0**. No connection retry.

1. Recheck exact staging images, targets, mounts, original wallet hold, schema,
   absent new roles, available resources and absence of in-flight financial
   dispatch. Drift blocks changes. Pause only staging API, payment worker,
   native observer and mailer; retain Lovable presentation/web and PostgreSQL.
   Verify sessions drain without killing unknown sessions. Capture table,
   sequence and original guard fingerprints in private storage on the VPS.
2. In that same SSH session export one logical backup directly into AES-GCM
   encryption in private Windows storage, at most 256 MiB / 180 seconds, with
   a separate current-user DPAPI-protected key. This copies staging personal
   and financial records locally. Authenticate the entire archive before
   restoring it. Use one isolated local restore/clone acceptance, at most 15
   minutes, 1 CPU / 1 GiB PostgreSQL RAM / 2 GiB tmpfs, no external network.
   Verify schema 45→68 and restricted API readiness with every original column
   value retained. The finite API probe also uses a separately bounded 384 MiB.
3. Only after that proof, upload the exact 40,828,928-byte archive in the next
   SSH session. Verify archive, manifest/config, image source label and API
   executable hashes. Install database owner, migrator, runtime and private
   wallet-operator separation; privately provision passwords with maintained
   psql SCRAM support; run the explicit migrator, grant the reviewed allowlist,
   verify original record projections and replace only the staging API.
   Preserve its identity key, gateway IPs and existing Lovable presentation.
   Runtime receives no migrator, operator or provider credential mount.
4. One final read-only reconciliation session is permitted only on failure or
   uncertainty. It does not retry the failed mutation. Financial/indexer/mailer
   workers remain paused after a successful installation. API opens only with
   the restricted role and all financial execution switches closed.

Use the [continuation controller](proposals/staging-wallet-rollout/foundation_continue.py),
which requires a new exact authorization record, a durable exclusive receipt and
the bound inputs. It cannot consume the previous authorization again.

## Stop and recovery boundaries

Stop before mutation on drift, in-flight dispatch or missing backup acceptance.
After any uncertain transport response, retain the record and do not redispatch.
After schema changes, no old schema-45 image, superuser application fallback,
downmigration or automatic live database restore is authorized. Keep financial
work closed and report the stage for a bounded forward-recovery decision.
Any additional session or time extension requires another explicit decision.

No production, Git push, DNS/gateway/firewall changes, provider calls, support
email, Turnkey disposition, permission change, enrollment opening, wallet creation,
device prompt, signing, export/recovery authority, sponsorship or funds movement.
These remain separate RSG-02 steps. Genuine customer ownership and financial
acceptance are not established by this foundation operation.
'''
    request_path=ROOT/'docs/rsg02/STAGING-FOUNDATION-CONTINUATION-APPROVAL.md';write(request_path,request)
    report={'status':'ROLLOUT_HELD_TRANSPORT_FAILURE_STAGING_RECONCILED_UNCHANGED','source_sha256':f.adapter.SOURCE,'approval_request_sha256':f.controller.REQUEST,'approval_reference':json.loads((ROOT/'docs/rsg02/foundation-rollout-authorization.json').read_text())['approval_reference'],'ssh_sessions_consumed':3,'new_provider_requests':0,'new_wallets_created':0,'host_image_uploads':0,'host_schema_migrations':0,'host_roles_changed':0,'staging_schema':45,'all_seven_staging_services_running':True,'operation_directory_absent':True,'original_wallet_hold_preserved':True,'backup_status':'FAILED_BEFORE_ARCHIVE_CREATED','failure_type':'BrokenPipeError','transport_root_cause':'NOT_RETAINED_NOT_DIAGNOSED','local_rollout_tests':22,'new_continuation_authorized':False,'continuation_request_sha256':f.sha(request_path),'continuation_inputs_sha256':manifest_sha,'previous_foundation_packet_artifacts_verified':len(source_index),'previous_foundation_packet_index_sha256':f.sha(f.adapter.PACKET/'index.json'),'observed_utc':datetime.datetime.now(datetime.timezone.utc).isoformat(),'limitations':['No new staging foundation acceptance.','No fresh real-provider evidence or customer wallet creation.','No funded transaction or production acceptance.','Earlier source-bound local proofs remain scoped local evidence.']}
    write(packet/'validation.json',report)
    for name in ['preflight-result.json','preflight-transport.json','reconciliation-result.json','reconciliation-metadata.json','backup-dispatch.json','final-ssh-session-reserved.json']:
        shutil.copyfile(run/name,packet/name)
    for folder_name in ['foundation-clone-e67f12675a','foundation-clone-52c8c4df89']:
        shutil.copyfile(BASE/folder_name/'validation.json',packet/(folder_name+'.json'))
    backup=json.loads((BASE/'staging-backup-7855c7328b/validation.json').read_text())
    write(packet/'failed-backup-summary.json',{k:backup.get(k) for k in ['status','failure_type','export','restore','elapsed_seconds','encrypted_archive_sha256','provider_requests']})
    shutil.copyfile(manifest_path,packet/'continuation-inputs.json');shutil.copyfile(request_path,packet/'continuation-request.md')
    shutil.copyfile(ROOT/'docs/rsg02/foundation-rollout-authorization.json',packet/'original-authorization.json')
    index={p.relative_to(packet).as_posix():f.sha(p) for p in packet.rglob('*') if p.is_file()}
    write(packet/'index.json',index);write(packet/'index.sha256',f.sha(packet/'index.json')+'  index.json\n')
    assert all(f.sha(packet/name)==h for name,h in index.items())
    summary=f'''# Foundation rollout execution result

The approved foundation rollout did **not** complete. The second SSH connection
failed before an encrypted backup archive was created. The final approved
read-only session verified no operation directory, schema 45 and all seven
original staging services running. No image upload, role change, migration,
provider call or wallet creation occurred. The original wallet remains held.

The three-session allowance is exhausted. The precise transport cause was not
retained; this report does not label it a timeout or authentication failure.
The isolated clone acceptance succeeded twice; 22 final local rollout tests pass.
The strengthened transport now retains safe failure classification and hashes.

Evidence: [immutable execution packet](../../evidence/reliability/RSG-02/2026-11-22/foundation-rollout-transport-held-3658a04bb63d/validation.json).
Packet index SHA-256: `{f.sha(packet/'index.json')}`.
The previous {len(source_index)}-artifact foundation packet remains verified and unchanged.

Next action: [bounded continuation request](STAGING-FOUNDATION-CONTINUATION-APPROVAL.md),
request SHA-256 `{f.sha(request_path)}`. No continuation is authorized yet.
Its three-session limit is new; it does not reset or reuse the consumed approval.
'''
    write(ROOT/'docs/rsg02/FOUNDATION-ROLLOUT-EXECUTION-RESULT.md',summary)
    print(json.dumps({'status':report['status'],'packet':packet.relative_to(ROOT).as_posix(),'packet_index_sha256':f.sha(packet/'index.json'),'continuation_request_sha256':f.sha(request_path),'tests':22,'provider_requests':0,'source_unchanged':f.fingerprint(f.sources())==f.adapter.SOURCE}),flush=True)
if __name__=='__main__':main()
