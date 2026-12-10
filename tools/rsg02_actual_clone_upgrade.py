"""Upgrade only an isolated local restore of the already approved encrypted staging copy."""
import argparse
import json
import os
from pathlib import Path
import secrets
import subprocess
import time
import uuid

import rsg02_encrypted_backup as backup
from rsg01_baseline import protect_private
from rsg02_release import ROOT, PACKET, ACCEPTED, fingerprint

IMAGE = 'sha256:7c803a0eeef07b0313a3ed7c2da932dc3d40993ed32a672ec29bfdcc749626e2'
NODE = 'node:24.10.0-bookworm-slim@sha256:b8d2197aff9129d16c801a3e3e1b2a873c4946480f5a310f38056df2268c38d9'


def main(base):
    base = base.resolve()
    assert base.is_relative_to(ROOT / '.local/rsg02')
    accepted = json.loads((PACKET / 'source-hashes.json').read_text())
    assert fingerprint(accepted) == ACCEPTED and all(backup.sha(ROOT/n) == h for n,h in accepted.items())
    original = base/'staging-backup-f708bb0be9'
    prior = json.loads((original/'validation.json').read_text())
    assert prior['status'] == 'PASS_EXECUTED_STAGING_DATABASE_EXPORT_AND_LOCAL_RESTORE_ONLY'
    archive = original/'database.pgcustom.azenc'
    assert backup.sha(archive) == prior['encrypted_archive_sha256']
    key = backup.dpapi((base/'backup-key-vault/staging-backup-f708bb0be9.dpapi').read_bytes(), False)
    folder = base/('actual-clone-upgrade-'+uuid.uuid4().hex[:10])
    folder.mkdir()
    protect_private(folder)
    deadline = time.monotonic()+900
    started = time.monotonic()
    results = {}

    def check(container, user, before):
        assert before['tables'] == prior['restore']['tables']
        assert before['sequences_sha256'] == prior['restore']['sequences_sha256']
        def command(args, **kwargs):
            result = subprocess.run(args, capture_output=True, timeout=min(kwargs.pop('timeout',90),max(1,deadline-time.monotonic())), **kwargs)
            assert result.returncode == 0, 'Isolated clone command failed; no raw record/config output emitted'
            return result
        def sql(statement):
            return command(['docker','exec','-i',container,'psql','-XqAt','-v','ON_ERROR_STOP=1','-U',user,'-d',user],input=statement.encode()).stdout.decode().strip()
        assert sql('SELECT count(*) FROM _sqlx_migrations WHERE success')=='45'
        columns = json.loads(sql("SELECT json_object_agg(tablename,columns) FROM (SELECT table_name AS tablename,json_agg(column_name ORDER BY ordinal_position) AS columns FROM information_schema.columns WHERE table_schema='public' AND table_name IN (SELECT tablename FROM pg_tables WHERE schemaname='public') GROUP BY table_name) x"))
        inspected = json.loads(command(['docker','inspect',container]).stdout)[0]
        assert inspected['HostConfig']['NetworkMode']=='none'
        env = dict(v.split('=',1) for v in inspected['Config']['Env'] if '=' in v)
        secret = folder/'clone-settings'
        secret.mkdir()
        password=env.get('POSTGRES_PASSWORD','')
        assert len(password)>=32 and all(c in '0123456789abcdef' for c in password), 'isolated generated database credential required'
        (secret/'database_url').write_text(f'postgres://{user}:{password}@127.0.0.1:5432/{user}')
        (secret/'identity_key').write_text(secrets.token_hex(32))
        (secret/'sandbox_token').write_text(secrets.token_hex(32))
        api = 'azums-rsg02-clone-api-'+uuid.uuid4().hex[:10]
        live = False
        try:
            command(['docker','image','inspect',IMAGE])
            command(['docker','image','inspect',NODE])
            values={'AZUMS_ENV':'staging','AZUMS_API_BIND':'127.0.0.1:8080','AZUMS_BROWSER_ORIGIN':'https://staging.getazums.com','AZUMS_HOSTED_ORIGIN':'https://staging.getazums.com','AZUMS_TRUSTED_PROXY_IP':'172.29.45.10','AZUMS_MAIL_DELIVERY':'smtp','AZUMS_MAIL_RECIPIENTS':'restore-proof@example.invalid','AZUMS_FAULTS_ENABLED':'false','AZUMS_LAB_ENABLED':'false','AZUMS_SIGNER_FIXTURE_ENABLED':'false','AZUMS_NATIVE_WALLETS_ENABLED':'false','AZUMS_PAYSTACK_ENABLED':'false','AZUMS_DATABASE_URL_FILE':'/run/secrets/database_url','AZUMS_IDENTITY_KEY_FILE':'/run/secrets/identity_key','AZUMS_SANDBOX_TOKEN_FILE':'/run/secrets/sandbox_token'}
            args=['docker','run','--pull=never','-d','--name',api,'--label','azums.test=rsg02-actual-clone-api','--network','container:'+container,'--memory','384m','--cpus','0.5','--pids-limit','128','--read-only','--cap-drop','ALL','--security-opt','no-new-privileges:true','--tmpfs','/tmp:size=32m','--mount','type=bind,source='+str(secret)+',target=/run/secrets,readonly']
            for k,v in values.items():args+=['-e',k+'='+v]
            command(args+[IMAGE])
            live=True
            javascript="let ok=false;for(let i=0;i<90;i++){try{const r=await fetch('http://127.0.0.1:8080/health/ready');if(r.status===200){ok=true;break}}catch{}await new Promise(r=>setTimeout(r,500))}if(!ok)process.exit(1);console.log('DATABASE_READY_ONLY');"
            answer=command(['docker','run','--pull=never','--rm','--network','container:'+container,'--memory','128m','--cpus','0.25','--pids-limit','64',NODE,'node','--input-type=module','-e',javascript],timeout=75)
            assert b'DATABASE_READY_ONLY' in answer.stdout
            assert sql('SELECT count(*) FROM _sqlx_migrations WHERE success')=='66'
            # Project each original column so legitimate added columns do not
            # masquerade as changes to pre-existing financial/customer values.
            statements=['CREATE TEMP TABLE original_row_proof(name text,n bigint,h text);']
            for table, names in sorted(columns.items()):
                quote=lambda name:'"'+name.replace('"','""')+'"'
                select=','.join(quote(n) for n in names)
                where=' WHERE version<=45' if table=='_sqlx_migrations' else ''
                literal=table.replace("'","''")
                statements.append("INSERT INTO original_row_proof SELECT '"+literal+"',count(*),encode(sha256(convert_to(COALESCE(string_agg(to_jsonb(t)::text,E'\\n' ORDER BY to_jsonb(t)::text COLLATE \"C\"),''),'UTF8')),'hex') FROM (SELECT "+select+' FROM public.'+quote(table)+where+") t;")
            statements.append("SELECT json_object_agg(name,json_build_object('rows',n,'sha256',h)) FROM original_row_proof;")
            projected=json.loads(sql('\n'.join(statements)))
            assert projected==before['tables'], 'Original columns/rows changed across clone upgrade'
            count=int(sql("SELECT count(*) FROM pg_tables WHERE schemaname='public'"))
            results.update(migrations_before=45,migrations_after=66,original_tables_verified=len(projected),original_columns_rows_and_prior_migration_journal_unchanged=True,public_tables_after=count,database_ready_only=True,provider_settings_mounted=False,workers_started=False,shared_network_namespace='network-disabled PostgreSQL clone',identity_key='new disposable clone key; historical decryption not attempted')
            return results
        finally:
            if live:
                checked=command(['docker','inspect','--format','{{index .Config.Labels "azums.test"}}',api]).stdout.decode().strip()
                assert checked=='rsg02-actual-clone-api'
                command(['docker','stop','--time','5',api])
                command(['docker','rm',api])

    status='FAIL'
    try:
        print(json.dumps({'stage':'actual_staging_copy_local_upgrade_only','vps_access':False,'provider_requests':0}),flush=True)
        backup.restore(archive,key,folder,deadline,post_restore=check)
        status='PASS_LOCAL_UPGRADE_OF_APPROVED_STAGING_COPY'
    finally:
        backup.write(folder/'validation.json',{'status':status,'source_sha256':ACCEPTED,'backend_image_id':IMAGE,'operator_sha256':backup.sha(Path(__file__)),'encrypted_backup_sha256':backup.sha(archive),'elapsed_seconds':round(time.monotonic()-started,3),'facts':results,'vps_used_by_this_test':False,'provider_requests':0,'live_records_modified':False,'limitations':['Source archive contains actual staging records copied under the specific backup approval; all processing here is local.','This does not test historical identity decryption, customer login, older hosted binary compatibility or genuine providers.','New migration scheduling rows may be initialized locally; no observers, payment workers, mailers or provider settings are started.']})
        print(json.dumps({'status':status,'result':str((folder/'validation.json').relative_to(ROOT))}),flush=True)


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('base',type=Path)
    main(parser.parse_args().base)
