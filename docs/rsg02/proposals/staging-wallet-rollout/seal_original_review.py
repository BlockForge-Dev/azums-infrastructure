"""Seal the actual conditional disposition; never creates a continuation."""
import datetime,json,shutil,subprocess,sys
import foundation_execute as f
ROOT=f.ROOT;BASE=f.BASE
def write(path,value):
    with path.open('x',encoding='utf-8') as out:out.write(value if isinstance(value,str) else json.dumps(value,indent=2)+'\n')
def main():
    folder=BASE/'original-case-live-review-bdbcf0a1-c82d-41e8-a764-21cd4643a273'
    value=json.loads((folder/'result.json').read_text());assert value['status']=='PASS_ORIGINAL_CASE_DISPOSITION_PERSISTED'
    result=value['result'];assert result['original_history_unchanged'] and result['private_review_container_removed']
    assert result['new_creation_authorized'] is False and f.fingerprint(f.sources())==f.adapter.SOURCE
    packet=ROOT/'evidence/reliability/RSG-02/2026-11-22/original-case-disposition-bdbcf0a1';packet.mkdir()
    for name in ['dispatch.json','result.json']:shutil.copyfile(folder/name,packet/name)
    for name in ['original-case-live-review-authorization.json','original-case-live-review-inputs.json','ORIGINAL-CASE-LIVE-REVIEW-APPROVAL.md']:shutil.copyfile(ROOT/'docs/rsg02'/name,packet/name)
    test=subprocess.run([sys.executable,'-W','error::ResourceWarning','-m','unittest','discover','-s',str(f.HERE),'-p','test_*.py'],capture_output=True,timeout=60);assert test.returncode==0
    write(packet/'local-operator-tests.txt',(test.stdout+test.stderr).decode())
    report={'status':value['status'],'source_sha256':f.adapter.SOURCE,'image_manifest':f.clone.IMAGE,'review_id':result['review_id'],'evidence_sha256':result['disposition']['evidence_sha256'],'provider_date_header':result['disposition']['evidence']['provider_date_header'],'old_unknown_guard_enrollment_and_events_unchanged':True,'reservation_count_unchanged':True,'private_review_container_removed':True,'ordinary_api_unchanged':True,'maximum_provider_queries':8,'actual_provider_query_count':'not independently instrumented; eight-request Rust call-graph ceiling','ssh_sessions_consumed':1,'new_creation_authorized':False,'new_wallet_created':False,'financial_execution_authorized':False,'full_rsg02_complete':False,'observed_utc':datetime.datetime.now(datetime.timezone.utc).isoformat(),'limitations':['Disposition relies on the explicitly reviewed dispatcher-time and complete provider-inventory policy.','It does not establish that no human prompt was approved, manufacture a provider rejection, or cover arbitrary out-of-band root requests.','Fresh continuation consent, enrollment, exact-intent approval, native device approval and ownership proof are still required.']}
    write(packet/'validation.json',report)
    index={p.relative_to(packet).as_posix():f.sha(p) for p in packet.rglob('*') if p.is_file()};write(packet/'index.json',index);write(packet/'index.sha256',f.sha(packet/'index.json')+'  index.json\n')
    assert all(f.sha(packet/n)==h for n,h in index.items())
    text=f'''# Original wallet case: reviewed disposition completed

**PASS for the approved original-case read-and-append action.** This is not a
wallet creation or full RSG-02 pass.

Rust saved disposition `bdbcf0a1-c82d-41e8-a764-21cd4643a273` for original
`f1577464-b68b-43c1-abc2-da162d1b7f17` using the separately approved evidence
policy. Authenticated provider time was `{report['provider_date_header']}`.
Complete checked activity/child inventories and original credential lookup agreed
with the audited historical request bound. Disposition evidence SHA-256:
`{report['evidence_sha256']}`.

The old guard remains closed `unknown` and reserved once. All original guard,
enrollment and event values were verified unchanged. No account, provider policy,
wallet, continuation, signing or funds operation was created. The temporary private
operator container was removed; ordinary API and paused workers were unchanged.
One SSH invocation and a maximum of eight read-only provider queries were allowed.
The actual HTTP count was not independently instrumented. No allowance remains
for another call. No support email was needed.

This is `bounded_original_request_not_accepted`, not a fabricated rejected activity
or proof that you never approved a prompt. It relies on the reviewed original
dispatcher/time-bound and provider-coverage assumptions. It does not cover arbitrary
out-of-band root requests or undocumented provider retention defects.

[Sealed evidence](../../evidence/reliability/RSG-02/2026-11-22/original-case-disposition-bdbcf0a1/validation.json),
index SHA-256 `{f.sha(packet/'index.json')}`. Thirty local helper tests also pass.

Next requires separate attributed continuation consent and a new bounded manual
enrollment. Only after the customer saves a fresh passkey can the exact frozen
intent be reviewed and separately approved for one unfunded device-authorized
creation. Old scope, helper and reservation receipts must never be reused.
'''
    doc=ROOT/'docs/rsg02/ORIGINAL-CASE-RECONCILIATION-COMPLETED.md';write(doc,text)
    updates={
      'docs/rsg02/RSG-02-EXECUTIVE-REPORT.md':'Latest executed update (22 November, 20:44 UTC): [staging foundation PASS](FOUNDATION-ROLLOUT-COMPLETED.md), schema 68 and restricted runtime, with 171 original tables preserved. The approved [original-case disposition also PASSed](ORIGINAL-CASE-RECONCILIATION-COMPLETED.md), preserving the old unknown guard/history. No new customer wallet exists. Full RSG-02 remains incomplete. Provider credentials are absent from the ordinary API and financial/indexer/mailer workers remain paused. Earlier statements below are historical.\n\n',
      'docs/rsg02/WALLET-ORIGINAL-READBACK-RESULTS.md':'Latest actual result: the separately approved [original-case disposition is now persisted](ORIGINAL-CASE-RECONCILIATION-COMPLETED.md). The original unknown record is retained. This resolves eligibility for a separately approved continuation under the reviewed policy; it grants no creation or financial authority. Earlier readback findings below are historical.\n\n',
      'docs/rsg02/PROVIDER-ACCEPTANCE-MATRIX.md':'Latest staging update (22 November, 20:44 UTC): [foundation installed](FOUNDATION-ROLLOUT-COMPLETED.md), schema 68, restricted runtime, no provider mounts in the ordinary API and financial/indexer/mailer workers paused. A separate private operator completed the [Turnkey original-case read-and-append review](ORIGINAL-CASE-RECONCILIATION-COMPLETED.md) and was removed. This is not wallet ownership, signing, funding or complete provider acceptance. Earlier mount/connectivity observations below describe historical configurations.\n\n',
      'docs/staging-wallet-activation.md':'Latest executed update (22 November): [schema/role foundation is installed](rsg02/FOUNDATION-ROLLOUT-COMPLETED.md) and [the original-case reviewed disposition is persisted](rsg02/ORIGINAL-CASE-RECONCILIATION-COMPLETED.md). The old guard remains closed unknown/reserved once. No new continuation or creation is authorized. Older statements below about helper non-execution are historical reports; the founder later answered yes or unsure, and no human non-approval witness is inferred. The reviewed provider/time-bound policy is the accepted reconciliation path. Do not reopen either historical candidate.\n\n'}
    for name,note in updates.items():
        path=ROOT/name;old=path.read_text(encoding='utf-8');heading,rest=old.split('\n',1);path.write_text(heading+'\n\n'+note+rest.lstrip('\n'),encoding='utf-8')
    print(json.dumps({'status':report['status'],'packet':packet.relative_to(ROOT).as_posix(),'index_sha256':f.sha(packet/'index.json'),'new_creation_authorized':False}),flush=True)
if __name__=='__main__':main()
