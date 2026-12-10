"""Bind final local artifacts and prepare two exact, still-unapproved actions."""
import difflib,json,pathlib,re,shutil,subprocess,sys
import foundation_execute as f
from patch_isolated_wallet_ui import WEB
import enrollment_spec as spec
ROOT=f.ROOT;BASE=f.BASE;HERE=f.HERE
def write(path,value):
    with path.open('x',encoding='utf-8') as out:out.write(value if isinstance(value,str) else json.dumps(value,indent=2)+'\n')
def main():
    pointer=json.loads((WEB.parent/'final-gate-current.json').read_text());gate=ROOT/pointer['folder'];passed=json.loads((gate/'validation.json').read_text())
    assert passed['status']=='PASS_FINAL_SOURCE_BOUND_ISOLATED_UI_GATE' and passed['tests']['numFailedTests']==0
    artifact=ROOT/pointer['artifact']['folder'];image=json.loads((artifact/'validation.json').read_text());source=image['frontend_source_sha256']
    assert f.sha(artifact/'ui-verified-oci.tar')==image['archive_sha256'] and f.fingerprint(f.sources())==f.adapter.SOURCE
    # Only public local controller constants change here. Nothing is executed.
    remote=HERE/'ui_rollout_remote.py';value=remote.read_text()
    for key,new in [('MANIFEST',image['manifest_digest']),('CONFIG',image['config_digest']),('ARCHIVE',image['archive_sha256']),('SOURCE',source)]:value,n=re.subn(r'^'+key+r"='[^']+'",key+'='+repr(new),value,flags=re.M);assert n==1
    value=re.sub(r"header\['archive_bytes'\]==\d+","header['archive_bytes']=="+str(image['archive_bytes']),value)
    value=value.replace('azums-wallet-ui:523c0035c0e3',image['tag']);value=value.replace('ui_enrollment_523c0035c0e3','ui_enrollment_'+source[:12]);remote.write_text(value,encoding='utf-8',newline='\n')
    for name in ['ui_rollout.py','enrollment_run.py']:
        path=HERE/name;value=path.read_text().replace('ui-enrollment-staging-523c0035c0e3','ui-enrollment-staging-'+source[:12])
        if name=='ui_rollout.py':value,n=re.subn(r"^ARTIFACT=BASE/'[^']+'",'ARTIFACT=BASE/'+repr(artifact.relative_to(BASE).as_posix()),value,flags=re.M);assert n==1
        path.write_text(value,encoding='utf-8',newline='\n')
    test=subprocess.run([sys.executable,'-W','error::ResourceWarning','-m','unittest','discover','-s',str(HERE),'-p','test_*.py'],capture_output=True,timeout=60);assert test.returncode==0
    packet=ROOT/'evidence/reliability/RSG-02/2026-11-22'/('wallet-ui-enrollment-prepared-'+source[:12]);packet.mkdir()
    write(packet/'local-control-tests.txt',(test.stdout+test.stderr).decode())
    for name in ['validation.json','vitest.json','lint.log','typescript.log','frontend-tests.log','build-and-actual-image-startup.log']:shutil.copyfile(gate/name,packet/('gate-'+name))
    for name in ['validation.json','frontend-source-hashes.json','compiled-output-hashes.json']:shutil.copyfile(artifact/name,packet/('artifact-'+name))
    relative='src/components/connected/native-wallets.tsx';original=ROOT/'apps/web'/relative;updated=WEB/relative
    diff=''.join(difflib.unified_diff(original.read_text().splitlines(True),updated.read_text().splitlines(True),fromfile='accepted/'+relative,tofile='candidate/'+relative));write(packet/'wallet-ui.diff',diff)
    changed=[name for name,h in passed['source_files'].items() if not (ROOT/'apps/web'/name).exists() or f.sha(ROOT/'apps/web'/name)!=h]
    assert set(changed)=={'src/components/connected/native-wallets.tsx','src/components/connected/native-wallet-continuation.test.tsx'},changed
    ui_controls=[HERE/n for n in ['ui_rollout.py','ui_rollout_remote.py','ui_service_spec.py','test_ui_service_spec.py','foundation_execute.py','foundation_run.py','recovery_install.py']]
    ui_manifest={'status':'PREPARED_NOT_AUTHORIZED','frontend_source_sha256':source,'backend_source_sha256':f.adapter.SOURCE,'image_manifest':image['manifest_digest'],'archive_sha256':image['archive_sha256'],'archive_bytes':image['archive_bytes'],'controls':{p.relative_to(ROOT).as_posix():f.sha(p) for p in ui_controls},'frontend_artifact_metadata_sha256':f.sha(artifact/'validation.json'),'source_hashes_sha256':f.sha(artifact/'frontend-source-hashes.json'),'source_changes_from_accepted_local_ui':changed}
    ui_inputs=ROOT/'docs/rsg02/wallet-ui-rollout-inputs.json';write(ui_inputs,ui_manifest)
    ui_doc=f'''# Staging Lovable wallet-handoff UI rollout approval

**Prepared, not executed.** The reviewed staging Rust backend is now schema 68.
The original-case disposition is recorded. No new customer wallet exists.
The current staging presentation still uses image `{f.spec_old if hasattr(f,'spec_old') else 'sha256:dcb9cbd2c6427cd48840670051839d5d1666986a7dd43cdf94f6fd88fb6be1b0'}`.

The isolated frontend preserves the accepted local Lovable layout, fonts, assets
and API contracts. One component changes: a saved expired registration no longer
prevents starting a backend-approved new setup. It rechecks permission and retains
old retry keys and device fences. A new local regression file covers this handoff.
The already-deployed frontend is an older artifact; the two-file comparison is
against accepted local source, not an assertion of a two-file diff from that image.

## Requested action

One pinned SSH session, at most 10 minutes, expected provider spend $0. Upload
exactly {image['archive_bytes']:,} bytes, verify archive/image/source hashes, then
replace **only staging web and presentation** with the compiled Lovable candidate.
Keep their existing commands, public origin, network aliases and private gateway
IPs. Set each presentation service to 512 MiB RAM / 0.35 CPU / 128 PIDs,
nonroot, read-only, no capabilities and no credential mounts or host ports.
Verify local anonymous HTTP rendering on both. If UI-only readiness fails, the
same session may restore the retained old UI image and verify it; never roll back
the backend or database. A lost result receives no automatic redispatch.

No API/schema/role/service-worker/production/DNS/TLS/firewall change, provider call,
scope opening, signing, wallet creation, customer funds, email or Git push.

Frontend source: `{source}`.
Backend source remains `{f.adapter.SOURCE}`.
Image: `{image['manifest_digest']}`.
Archive SHA-256: `{image['archive_sha256']}`.
Inputs SHA-256: `{f.sha(ui_inputs)}`.

[Exact input manifest](wallet-ui-rollout-inputs.json).
[Reviewable component diff](../../evidence/reliability/RSG-02/2026-11-22/{packet.name}/wallet-ui.diff).
Final sequential gate: lint and TypeScript pass; {passed['tests']['numPassedTests']}
frontend tests pass, {passed['tests']['numPendingTests']} existing optional tests
remain skipped; all four new UI regressions execute. Build, every OCI blob and
nonroot network-isolated actual-image HTTP startup pass. No authenticated hosted
customer acceptance or wallet ownership is claimed by this local packet.

RSG-02 requires separate deployment approval. Existing foundation/provider
allowances are consumed and do not authorize this action.
'''
    ui_request=ROOT/'docs/rsg02/WALLET-UI-ROLLOUT-APPROVAL.md';write(ui_request,ui_doc)
    enrollment_controls=[HERE/n for n in ['enrollment_run.py','enrollment_remote.py','enrollment_spec.py','customer_wallet_browser.cjs','wallet_foreground.py','test_enrollment_spec.py','test_enrollment_run.py','foundation_execute.py','foundation_run.py','recovery_install.py']]
    enrollment={'status':'PREPARED_NOT_AUTHORIZED','candidate_id':spec.CANDIDATE,'continuation_id':spec.CONTINUATION,'frontend_source_sha256':source,'ui_request_sha256':f.sha(ui_request),'controls':{p.relative_to(ROOT).as_posix():f.sha(p) for p in enrollment_controls},'maximum_ssh_sessions':3,'maximum_provider_queries':8,'maximum_scope_seconds':900,'provider_cost_ceiling_usd':'0.01','wallet_creation_authorized':False}
    enrollment_inputs=ROOT/'docs/rsg02/wallet-enrollment-preparation-inputs.json';write(enrollment_inputs,enrollment)
    enrollment_doc=f'''# One founder customer enrollment preparation approval

**Prepared, not active. This permits no provider wallet creation or arming.**

Candidate: `{spec.CANDIDATE}`.
Continuation: `{spec.CONTINUATION}`.
Only tenant `{spec.ORG}`, owner `{spec.OWNER}` (founder@getazums.com),
Turnkey parent `{spec.PARENT}`. Original case and all old counters/records remain.

## Preconditions and finite execution

First deploy the separately reviewed UI artifact. Open one visibly controlled
Chrome using the retained dedicated customer profile; reuse its legitimate session
where available. Never read/export credentials, copy cookies, substitute QA login
or create a virtual authenticator. Restrict page requests to staging.getazums.com.
The window cannot start until a fresh backend session check confirms the exact
founder/MFA/workspace and Windows foreground PID matches that controlled Chrome.
An expired session or invisible window consumes no enrollment/provider allowance.

After those checks, at most three pinned SSH sessions / 30 minutes overall:

1. Up to **eight read-only Turnkey queries in 20 seconds**, expected cost $0,
   incremental ceiling $0.01. The private restricted Rust operator re-observes
   original evidence and conditionally appends this separate continuation consent.
   No reusable provider policy is added. If evidence conflicts, keep the hold.
   Mount one public manual-enrollment scope into only staging API. Its expiry is
   at most 15 minutes from issuance; display absolute UTC/Lagos expiry before the
   native passkey prompt. The customer enrollment's earlier backend expiry also
   applies. Ordinary API gets no Turnkey, Alchemy, operator or migrator credential.
   Automatic provisioning approval remains absent, transfers and Paystack remain
   disabled, and payment/indexer/mail workers remain paused.
2. Use the actual Lovable form to admit one founder enrollment. The customer saves
   their own passkey using the native device prompt; any PIN stays in Windows.
   After Rust acknowledges registration, export one frozen **public** intent to
   private local storage for exact review. The export reads the stored public
   registration; it never exports a private key. No provider queries in this step.
   No guard is prepared/reserved, no provider request is submitted, and no account
   is relabelled connected. A failure/uncertain reply is held without automatic retry.
3. On completion/timeout/failure, remove the API scope mount and stop/remove its
   finite watchdog, keeping restricted API health and the three workers paused.
   The independent watchdog has ordinary runtime credentials only, at most
   256 MiB / 0.25 CPU, stops at expiry and cannot review/arm/create/sign anything.
   Scope and continuation checks reject expiry automatically even if SSH cleanup
   is unavailable. Do not extend time, delete old guards or reset markers.

Two brief staging API configuration replacements are allowed, at most 60 seconds
each. No database migration, production/frontend/DNS/TLS/firewall change, provider
permission, support email, purchase, signing/export/recovery authority, broadcast,
gas funding, money movement or Git push. Authentication stamps for the approved
read-only provider queries are not customer wallet signatures.

## Custody and next decision

This is registration/preparation consent, **not exact-intent creation consent**.
The proposed future child would have one customer passkey root, quorum 1, no
platform API key/service user and only Solana/EVM account derivations. It stays
unfunded. The full frozen body/hash, active expiry and native Turnkey root device
approval require a later distinct review before one creation can be attempted.
No such body or hash exists until the customer registration is accepted.

Inputs SHA-256: `{f.sha(enrollment_inputs)}`.
[Exact controls](wallet-enrollment-preparation-inputs.json).
[Original disposition](ORIGINAL-CASE-RECONCILIATION-COMPLETED.md).

Forty-four offline rollout/scope/readiness tests pass. The native process-ID
probe was checked using fresh about:blank Chrome only; it is not customer-device
or ownership acceptance. The real workflow remains unexecuted. This fresh RSG-02
approval is required for provider reads, the new attributed continuation and
staging configuration; earlier dispositions and creation permissions cannot be reused.
'''
    enrollment_request=ROOT/'docs/rsg02/WALLET-ENROLLMENT-PREPARATION-APPROVAL.md';write(enrollment_request,enrollment_doc)
    for file in [ui_inputs,ui_request,enrollment_inputs,enrollment_request]:shutil.copyfile(file,packet/file.name)
    report={'status':'PASS_FINAL_LOCAL_UI_GATE_AND_PREPARED_ACTIONS_ONLY','frontend_source_sha256':source,'backend_source_unchanged':f.adapter.SOURCE,'image':image,'tests':passed['tests'],'control_tests':44,'ui_request_sha256':f.sha(ui_request),'enrollment_request_sha256':f.sha(enrollment_request),'deployed':False,'provider_queries':0,'new_enrollment_window_open':False,'new_wallet_created':False,'full_rsg02_complete':False,'retained_failures':['Earlier isolated runs lacked two original relative test fixtures; exact originals were copied without changing their assertions.','Concurrent compiler/test load hit one existing 5-second test timeout. Sequential one-worker final regression passed with original timeouts.','New test typing/Windows line endings were corrected and final lint, TypeScript, full tests and image build repeated.','Earlier UI build artifacts remain retained and are superseded by this source-bound candidate.']}
    write(packet/'validation.json',report);index={p.relative_to(packet).as_posix():f.sha(p) for p in packet.rglob('*') if p.is_file()};write(packet/'index.json',index);write(packet/'index.sha256',f.sha(packet/'index.json')+'  index.json\n')
    assert all(f.sha(packet/n)==h for n,h in index.items())
    print(json.dumps({'status':report['status'],'packet':packet.relative_to(ROOT).as_posix(),'index_sha256':f.sha(packet/'index.json'),'ui_request_sha256':f.sha(ui_request),'enrollment_request_sha256':f.sha(enrollment_request)}),flush=True)
if __name__=='__main__':main()
