"""Seal local Linux acceptance and prepare, never execute, a staging request."""
import datetime,json,re,shutil,stat,subprocess,sys
import validate_replacement_local as gate

def main():
    root,base,here=gate.ROOT,gate.BASE,gate.approved.HERE
    source=gate.approved.f.fingerprint(gate.manifest());assert source=='26890f11bad8a1f7e6ae6fe3997ae6f73e222b656c4cfb73602a7936ca39b702'
    linux=base/'linux-26890f11bad8-06d970f6';release=json.loads((linux/'release-image.json').read_text())
    assert release['source_sha256']==source and gate.approved.f.sha(root/release['archive'])==release['archive_sha256']
    runtime_path=gate.approved.BASE/'linux-authority-3d03e5cd65/validation.json'
    runtime=json.loads(runtime_path.read_text());assert runtime['status']=='PASS_ACTUAL_LINUX_IMAGE_DATABASE_AUTHORITY_AND_STARTUP'
    assert runtime['source_sha256']==source and runtime['image_id']==release['image_id']
    assert runtime['underlying_check']['status']=='PASS_LOCAL_DATABASE_AUTHORITY_AND_ACTUAL_STARTUP'
    clone_path=base/'clone69-06f2933460/result.json';clone=json.loads(clone_path.read_text())
    assert clone['status']=='PASS_RETAINED_ACTUAL_COPY_LOCAL_SCHEMA69_UPGRADE'
    assert clone['source_sha256']==source and clone['facts']['migrations_after']==69
    assert clone['facts']['original_column_values_unchanged'] and clone['facts']['original_sequences_unchanged']
    recheck=json.loads((base/'staging-readonly-recheck/result.json').read_text())
    assert recheck['status']=='PASS_READONLY_BASELINE'
    assert recheck['result']['provider_requests']==recheck['result']['database_writes']==recheck['result']['service_changes']==0
    packet=root/'evidence/reliability/RSG-02/2026-11-23/linux-release-26890f11bad8-prepared'
    assert not packet.exists();packet.mkdir(parents=True)
    write=gate.approved.f.controller.save
    tested=subprocess.run([sys.executable,'-m','unittest','discover','-s',str(here),'-p','test_replacement_*.py','-v'],capture_output=True,timeout=60)
    (packet/'rollout-tests.log').write_bytes(tested.stdout+tested.stderr)
    assert tested.returncode==0 and b'Ran 20 tests' in tested.stderr
    for name,value in [('release-image.json',release),('linux-runtime.json',runtime),('retained-clone.json',clone),('staging-readonly.json',recheck)]:write(packet/name,value)
    shutil.copyfile(linux/'build.log',packet/'linux-build.log');shutil.copyfile(linux/'export.log',packet/'oci-export.log')
    counts=re.findall(r'test result: ok\. (\d+) passed; (\d+) failed;', (linux/'build.log').read_text())
    assert counts and all(failed=='0' for _,failed in counts)
    rust_count=sum(int(passed) for passed,_ in counts)
    assert rust_count==295
    failed=gate.approved.BASE/'linux-authority-35db120563/validation.json'
    write(packet/'preserved-first-linux-harness-failure.json',{'failure':json.loads(failed.read_text()),
        'classification':'Docker HTTP probe process startup exceeded 10 seconds; the application image was unchanged',
        'correction':'Named probe cleanup, 30-second container-process startup bound, unchanged one-second HTTP deadline; serial rerun passed',
        'first_adapter_sha256':gate.approved.f.sha(base/'linux-runtime-adapter/controller.py'),
        'corrected_adapter_sha256':gate.approved.f.sha(base/'linux-runtime-adapter-v2/controller.py')})
    files=['replacement_rollout.py','replacement_rollout_remote.py','replacement_service_spec.py','replacement_grants_delta.sql',
        'replacement_clone_probe.py','clone_acceptance.py','encrypted_transport.py','backup_adapter.py','foundation_run.py',
        'foundation_execute.py','recovery_install.py','validate_replacement_local.py',
        'test_replacement_rollout.py','test_replacement_service_spec.py','test_replacement_recheck.py']
    controls={str((here/name).relative_to(root)).replace('\\','/'):gate.approved.f.sha(here/name) for name in files}
    for relative in ['tools/rsg02_encrypted_backup.py','tools/rsg01_baseline.py','tools/rsg02_release.py']:
        controls[relative]=gate.approved.f.sha(root/relative)
    inputs={'status':'PREPARED_NOT_AUTHORIZED','source_sha256':source,'release':release,
        'image_ids':list(dict.fromkeys([release['image_id'],release['oci_manifest_digest'],release['oci_config_digest']])),
        'controls':controls,'limits':{'ssh_sessions':3,'overall_seconds':1800,'export_seconds':180,'restore_seconds':900,'export_bytes':256*2**20},
        'local_packet_index_sha256':json.loads((root/'docs/rsg02/preparation-replacement-local-result.json').read_text())['index_sha256'],
        'linux_runtime_result_sha256':gate.approved.f.sha(runtime_path),'retained_clone_result_sha256':gate.approved.f.sha(clone_path),
        'readonly_recheck_result_sha256':gate.approved.f.sha(base/'staging-readonly-recheck/result.json'),
        'provider_requests':0,'wallet_creation_authorized':False,'production_changes_authorized':False}
    input_path=root/'docs/rsg02/preparation-replacement-rollout-inputs.json';write(input_path,inputs)
    control_folder=packet/'controls';control_folder.mkdir()
    for relative,digest in controls.items():
        target=control_folder/relative;target.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(root/relative,target)
        assert gate.approved.f.sha(target)==digest
    write(packet/'rollout-inputs.json',inputs)
    request=f'''# Review: exact staging schema-69 API rollout

**Prepared only. This document does not authorize execution.**

The [local repair](PREPARATION-REPLACEMENT-LOCAL-RESULTS.md) passed its scoped gate.
The exact Linux image passed {rust_count} Rust tests and all 20 actual Linux
startup/role checks. A retained actual staging copy upgraded 45 to 69 with all
original values across 171 tables and original sequence values retained. The
separately approved fresh read-only recheck found staging at schema 68, with the
expected UI/backend, no customer wallet or candidate enrollment, and workers paused.
Twenty offline rollout/control tests passed. These are not genuine wallet acceptance.

## Exact approved action being requested

Up to **three pinned SSH sessions and 30 minutes overall**, including up to
30 minutes staging API maintenance. Expected additional provider cost: **$0**.

1. Verify the exact existing staging baseline and preserved identity/database
   mount sources. Pause only the staging API. Make one encrypted export of the
   actual staging database: at most 256 MiB and 180 seconds. This copies staging
   personal and financial records to private Windows storage, protected with
   authenticated encryption and a current-user DPAPI key. Restore only into an
   isolated local clone, for at most 15 minutes, and verify schema 68 to 69, every
   original table value, sequence value and restricted API readiness. No restore
   over staging is authorized.
2. Only after that fresh clone proof passes, upload the exact verified OCI archive,
   apply migration 69 with the existing separate migrator, and grant only SELECT
   on the new review table to runtime/operator plus INSERT to the private operator.
   Replace only the staging API with this tested image. Keep current keys, DB URL
   sources, networks, gateway addresses and Lovable UI. Compare every original
   table value and sequence before starting the API; only the migration journal
   receives its new entry. Verify readiness, restricted mounts and closed flags.
3. Reserve one connection for bounded failure reconciliation/recovery. Never rerun
   the migration automatically. If schema remains 68 and its data is unchanged,
   restore the original API configuration. If exact schema 69 is accepted, finish
   only the reviewed narrow grants and start the same reviewed API image. Stop a
   lingering migration container only if its exact image/scope is verified. Never
   restore the database, reset a guard, or retry a financial/provider operation.
   Unknown schema or mismatched evidence keeps the API held. If the allowance is
   exhausted, further recovery requires separate approval.

The schema-68 binary cannot be used as a rollback after schema 69 is committed.
Recovery after that point is forward only. A failed precondition may leave the
staging API paused; production is not part of this action.

## Authority stays closed

Financial, native-observer and mailer workers remain paused. No provider queries,
provider permission, wallet/enrollment activation, passkey/device prompt, signing,
export of private keys, funding, transfers, Paystack collection, email, production
configuration, DNS, or Git push is authorized. No approval/disposition/enrollment
row is inserted by this rollout. The original unknown guard and expired unused
preparation remain unchanged. Any later wallet attempt needs fresh provider and
founder/device approvals under its own bounded scope.

## Immutable artifact and controls

- Source/compile input fingerprint: `{source}`.
- Linux binary SHA-256: `{release['linux_binary_sha256']}`.
- OCI archive SHA-256: `{release['archive_sha256']}`, {release['archive_bytes']:,} bytes.
- OCI manifest: `{release['oci_manifest_digest']}`.
- OCI configuration: `{release['oci_config_digest']}`.
- Local load identity: `{release['image_id']}`. The verified OCI load may expose
  its manifest/config identity; only those three pinned identities are admitted.
- Preserved UI image: `sha256:b5e663f7a6426ac8bb5ede737e2fc862f23a39c50c804b0ce504ea37bd6e82e0`.
- [Frozen inputs](preparation-replacement-rollout-inputs.json), SHA-256
  `{gate.approved.f.sha(input_path)}`. Any control or artifact mismatch blocks execution.

RSG-02 requires this separate approval because the previous local repair and
read-only recheck did not authorize image upload, maintenance, data export or
schema/service changes. Their allowances cannot authorize this action.
'''
    request_path=root/'docs/rsg02/PREPARATION-REPLACEMENT-ROLLOUT-APPROVAL.md'
    with request_path.open('x',encoding='utf-8',newline='\n') as output:output.write(request)
    (packet/'rollout-request.md').write_text(request,encoding='utf-8',newline='\n')
    manifest={'status':'PASS_LOCAL_LINUX_RELEASE_PREPARATION_NOT_DEPLOYED','source_sha256':source,
        'rust_tests':rust_count,'linux_runtime_checks':len(runtime['underlying_check']['facts']),
        'retained_tables_verified':clone['facts']['original_tables_verified'],'rollout_tests':20,
        'request_sha256':gate.approved.f.sha(request_path),'inputs_sha256':gate.approved.f.sha(input_path),
        'staging_readonly_connections_executed':1,'staging_mutations_executed':0,'provider_calls':0,
        'wallets_created':0,'rsg02':'IN_PROGRESS_NOT_COMPLETE'}
    write(packet/'manifest.json',manifest)
    write(packet/'index.json',{p.relative_to(packet).as_posix():gate.approved.f.sha(p) for p in sorted(packet.rglob('*')) if p.is_file()})
    (packet/'index.sha256').write_text(gate.approved.f.sha(packet/'index.json')+'  index.json\n',encoding='ascii')
    assert all(gate.approved.f.sha(packet/name)==digest for name,digest in json.loads((packet/'index.json').read_text()).items())
    write(root/'docs/rsg02/preparation-replacement-linux-result.json',{**manifest,'packet':packet.relative_to(root).as_posix(),'index_sha256':gate.approved.f.sha(packet/'index.json')})
    for path in packet.rglob('*'):
        if path.is_file():path.chmod(stat.S_IREAD)
    print(json.dumps({**manifest,'packet':str(packet)}),flush=True)

if __name__=='__main__':main()
