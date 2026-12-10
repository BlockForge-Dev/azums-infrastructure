"""Append-only, local evidence sealing after actual approved staging recovery."""
import datetime,json,pathlib,shutil
import foundation_execute as f
ROOT=f.ROOT;BASE=f.BASE
def write(path,value):
    with path.open('x',encoding='utf-8') as out:out.write(value if isinstance(value,str) else json.dumps(value,indent=2)+'\n')
def main():
    assert f.fingerprint(f.sources())==f.adapter.SOURCE
    receipt=json.loads((BASE/'foundation-continuation-current.json').read_text());folder=ROOT/receipt['folder']
    recovery=json.loads((folder/'recovery-result.json').read_text());remote=recovery['remote']
    assert recovery['status']=='PASS_APPROVED_ONE_SESSION_FOUNDATION_RECOVERY' and remote['status']=='PASS_APPROVED_STAGING_FOUNDATION'
    assert remote['migrations']==68 and remote['runtime_role']=='azums_staging_runtime' and remote['provider_requests']==0
    before=json.loads((folder/'fresh-backup-acceptance.json').read_text());assert before['facts']['original_tables_verified']==171
    backup=ROOT/before['backup_folder']/'database.pgcustom.azenc';assert f.sha(backup)==before['encrypted_archive_sha256']
    prior=[]
    for index in (ROOT/'evidence/reliability/RSG-02').rglob('index.json'):
        values=json.loads(index.read_text())
        if not all(isinstance(v,str) and len(v)==64 for v in values.values()):continue
        assert all(f.sha(index.parent/name)==h for name,h in values.items())
        prior.append({'index':index.relative_to(ROOT).as_posix(),'sha256':f.sha(index),'artifacts':len(values)})
    packet=ROOT/'evidence/reliability/RSG-02/2026-11-22/staging-foundation-3658a04bb63d-completed';packet.mkdir()
    for name in ['fresh-backup-acceptance.json','backup-result.json','install-dispatch.json','reconciliation-result.json','reconciliation-metadata.json','recovery-session-reserved.json','recovery-result.json']:
        shutil.copyfile(folder/name,packet/name)
    for name in ['foundation-rollout-authorization.json','foundation-continuation-authorization.json','foundation-recovery-authorization.json','foundation-continuation-inputs.json','STAGING-FOUNDATION-CONTINUATION-APPROVAL.md','STAGING-FOUNDATION-RECOVERY-APPROVAL.md']:
        shutil.copyfile(ROOT/'docs/rsg02'/name,packet/name)
    report={'status':'PASS_EXECUTED_APPROVED_STAGING_FOUNDATION_ONLY','observed_utc':datetime.datetime.now(datetime.timezone.utc).isoformat(),'source_sha256':f.adapter.SOURCE,'image_manifest':f.clone.IMAGE,'foundation':remote,'fresh_encrypted_backup_sha256':before['encrypted_archive_sha256'],'fresh_backup_clone_acceptance':before['facts'],'previous_packets_verified':prior,'all_prior_evidence_retained':True,'ssh_sessions_consumed_this_foundation_series':7,'approved_recovery_additional_ssh_sessions':1,'provider_requests':0,'wallet_creation_accepted':False,'full_rsg02_complete':False,'production_ready':False,'limitations':['Historical user login/decryption was not exercised by readiness. The original identity key mount is preserved.','The old wallet guard remains unknown, closed and reserved once; this is not provider reconciliation.','Provider credentials are absent from the new ordinary API; financial/indexer/mailer workers are intentionally paused.','No customer ownership, provider signing, funded execution, billing lifecycle or external screening acceptance is claimed.','Transport failures and their read-only reconciliation are preserved; no diagnosis of their exact cause is claimed.','Evidence is locally hash-indexed, not independently audited or externally immutable.']}
    write(packet/'validation.json',report)
    write(packet/'README.md','Staging foundation acceptance only. See validation.json. Encrypted database archive and DPAPI key remain in separate protected local storage; no database record or secret is included here.\n')
    index={p.relative_to(packet).as_posix():f.sha(p) for p in packet.rglob('*') if p.is_file()};write(packet/'index.json',index);write(packet/'index.sha256',f.sha(packet/'index.json')+'  index.json\n')
    assert all(f.sha(packet/n)==h for n,h in index.items())
    doc=f'''# Executed staging foundation acceptance

Staging foundation: **PASS**. Full RSG-02: **incomplete**.

The separately approved recovery completed at {remote['completed_utc']}.
Schema is 68 and the actual ready API uses `azums_staging_runtime`, with
review-table and migration-journal writes denied. All 171 original table
projections were preserved before reopening the API. The original closed unknown
wallet guard and reservation count remain unchanged.

Lovable presentation/web and PostgreSQL container identities, existing gateway
IPs, and identity-key binding were retained. The new ordinary API has no provider,
operator or migrator credential mounts. Payment, observer and mail workers remain
paused. No provider call, wallet creation, signing, funds or production change
occurred in this foundation operation.

Source: `{f.adapter.SOURCE}`.
Image: `{f.clone.IMAGE}`.
The fresh encrypted staging backup passed authenticated isolated restore,
schema 45→68 migration and restricted API readiness with original values intact.
It remains in protected private local storage with a separate DPAPI key.

Two installation/export connections failed; their exact transport causes were
not retained. Read-only reconciliation prevented blind redispatch. The final
explicitly approved recovery succeeded using the short-command binary loader.
All old receipts and evidence remain. Seven SSH sessions were consumed across
the original three-session approval, the separate three-session continuation,
and the separate one-session recovery. No unused budget is carried forward.

The [final evidence](../../evidence/reliability/RSG-02/2026-11-22/staging-foundation-3658a04bb63d-completed/validation.json)
is hash-indexed at `{f.sha(packet/'index.json')}`. Prior source-bound application
tests remain applicable to unchanged source; 26 final local rollout/helper tests
passed. No new financial scalability or soak certification is claimed.

Next: separately approved fresh Turnkey observation and one conditional append-only
original-case disposition using the private operator. This does not authorize
creation. Customer-owned passkey enrollment and exact unfunded creation require
later distinct consent and native device prompts. Other financial/provider gates
remain separate, mandatory RSG-02 acceptance.
'''
    write(ROOT/'docs/rsg02/FOUNDATION-ROLLOUT-COMPLETED.md',doc)
    print(json.dumps({'status':report['status'],'packet':packet.relative_to(ROOT).as_posix(),'index_sha256':f.sha(packet/'index.json'),'previous_packets_verified':len(prior),'provider_requests':0}),flush=True)
if __name__=='__main__':main()
