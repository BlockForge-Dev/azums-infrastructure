"""Real PGDATA ENOSPC and cgroup OOM on restored, network-isolated QA copies.

Never accepts a database URL. The host filesystem is not filled. A supervisor
keeps the bounded tmpfs mounted while PostgreSQL is restarted after ENOSPC.
"""
from pathlib import Path
import argparse,hashlib,json,re,secrets,subprocess,time,uuid
from rsg01_baseline import ROOT,protect_private
USER='azums_commercial_qa'

def drill(durability):
    origin=(ROOT/durability).resolve()
    assert origin.parent==ROOT/'.local/rsg01' and origin.name.startswith('durability-')
    accepted=json.loads((origin/'validation.json').read_text());assert accepted['status']=='PASS' and accepted['real_provider_requests']==0
    backup=origin/'recovery-point-1.dump';expected=accepted['scenarios'][0]['backup_sha256']
    assert hashlib.sha256(backup.read_bytes()).hexdigest()==expected
    folder=ROOT/'.local/rsg01'/('resources-'+uuid.uuid4().hex[:12]);folder.mkdir();protect_private(folder)
    (folder/'password').write_text(secrets.token_hex(32))
    image=re.findall(r'^\s*image:\s*(postgres:\S+@sha256:[0-9a-f]{64})\s*$',(ROOT/'compose.yaml').read_text(),re.M)[0]
    results=[]
    def command(args,**kw):return subprocess.run(args,capture_output=True,**kw)
    for mode in ['pgdata_full','cgroup_oom']:
        name='azums-rsg01-resource-'+uuid.uuid4().hex[:12];started=time.perf_counter()
        def docker(*args,check=True,**kw):return command(['docker',*args],check=check,**kw)
        def sql(query,check=True):return docker('exec','-i',name,'psql','-U',USER,'-d',USER,'-qAt','-v','ON_ERROR_STOP=1','-v','VERBOSITY=verbose',input=query.encode(),check=check)
        def ready():
            for _ in range(150):
                if docker('exec',name,'pg_isready','-h','127.0.0.1','-U',USER,'-d',USER,check=False).returncode==0:return
                time.sleep(.2)
            raise RuntimeError('isolated resource database did not recover')
        fingerprint="""CREATE FUNCTION pg_temp.original_fingerprint() RETURNS jsonb LANGUAGE plpgsql AS $$ DECLARE r record;out jsonb:='{}';v jsonb;BEGIN FOR r IN SELECT tablename FROM pg_tables WHERE schemaname='public' AND tablename NOT LIKE 'rsg_resource_%' ORDER BY tablename LOOP EXECUTE format('SELECT jsonb_build_object(''rows'',count(*),''sha256'',encode(sha256(convert_to(coalesce(string_agg(j::text,'','' ORDER BY j::text),''''),''UTF8'')),''hex'')) FROM (SELECT to_jsonb(t) j FROM public.%I t) s',r.tablename) INTO v;out:=out||jsonb_build_object(r.tablename,v);END LOOP;RETURN out;END;$$; SELECT pg_temp.original_fingerprint();"""
        try:
            args=['run','-d','--name',name,'--label','azums.test=rsg01-resource','--network','none','--cpus','2','--memory','1024m' if mode=='pgdata_full' else '256m','--memory-swap','1024m' if mode=='pgdata_full' else '256m','--pids-limit','128','-e','POSTGRES_USER='+USER,'-e','POSTGRES_DB='+USER,'-e','POSTGRES_PASSWORD_FILE=/run/secrets/password','--mount',f'type=bind,source={folder/"password"},target=/run/secrets/password,readonly']
            if mode=='pgdata_full':
                args+=['--tmpfs','/rsg-volume:rw,size=256m','-e','PGDATA=/rsg-volume/pgdata','--entrypoint','bash',image,'-c','docker-entrypoint.sh postgres -c shared_buffers=32MB -c max_connections=16 & while :; do sleep 1; done']
            else:args += [image,'postgres','-c','shared_buffers=32MB','-c','max_connections=16']
            docker(*args);ready()
            assert docker('inspect','--format','{{index .Config.Labels "azums.test"}}',name).stdout.decode().strip()=='rsg01-resource'
            with backup.open('rb') as data:
                subprocess.run(['docker','exec','-i',name,'pg_restore','-U',USER,'-d',USER,'--no-owner','--exit-on-error'],stdin=data,stdout=subprocess.DEVNULL,stderr=subprocess.PIPE,check=True)
            before=json.loads(sql(fingerprint).stdout);assert len(before)>=214
            sql("CREATE TABLE rsg_resource_probe(id integer PRIMARY KEY);INSERT INTO rsg_resource_probe VALUES(1)")
            if mode=='pgdata_full':
                docker('exec',name,'dd','if=/dev/zero','of=/rsg-volume/rsg-reserve.bin','bs=1M','count=16','conv=fsync')
                full=docker('exec',name,'dd','if=/dev/zero','of=/rsg-volume/rsg-pressure.bin','bs=1M','count=256','conv=fsync',check=False)
                assert full.returncode!=0 and b'No space left' in full.stderr,full.stderr[-500:]
                filesystem=docker('exec',name,'df','-P','/rsg-volume/pgdata').stdout.decode();assert '100%' in filesystem,filesystem
                failed=sql("BEGIN;INSERT INTO rsg_resource_probe VALUES(2);CREATE TABLE rsg_resource_uncommitted AS SELECT repeat('x',8192) FROM generate_series(1,64);COMMIT;",check=False)
                assert failed.returncode!=0,'the disk-full write must not be accepted'
                (folder/'pgdata-error.log').write_bytes(failed.stderr)
                docker('exec','--user','postgres',name,'pg_ctl','-D','/rsg-volume/pgdata','-m','immediate','-w','stop',check=False)
                # Only these two fixed, explicitly created files are removed.
                # No PostgreSQL file or arbitrary computed filesystem path is deleted.
                docker('exec',name,'rm','--','/rsg-volume/rsg-pressure.bin','/rsg-volume/rsg-reserve.bin')
                docker('exec','--user','postgres',name,'pg_ctl','-D','/rsg-volume/pgdata','-l','/tmp/rsg-resource-restart.log','-w','-t','30','start')
                ready();extra={'pgdata_filesystem_bytes':256*2**20,'filesystem_full_observed':True,'postgres_write_rejected':True,'host_disk_exhausted':False,'postgres_restarted_with_same_mount':True}
            else:
                def events():return dict((k,int(v)) for k,v in (line.split() for line in docker('exec',name,'cat','/sys/fs/cgroup/memory.events').stdout.decode().splitlines()))
                old=events();failed=sql("SET statement_timeout='30s';BEGIN;INSERT INTO rsg_resource_probe VALUES(2);SELECT octet_length(repeat(md5(random()::text),16000000));COMMIT;",check=False)
                assert failed.returncode!=0,'memory allocation should fail under the cgroup limit'
                (folder/'oom-error.log').write_bytes(failed.stderr)
                running=docker('inspect','--format','{{.State.Running}}',name).stdout.decode().strip()=='true'
                if not running:docker('start',name)
                ready();new=events();assert new['oom_kill']>old['oom_kill'],(old,new)
                extra={'cgroup_memory_bytes':256*2**20,'oom_events_before':old,'oom_events_after':new,'real_cgroup_oom_kill_observed':True,'container_restart_required':not running}
            after=json.loads(sql(fingerprint).stdout);assert before==after,'financial/evidence/auth rows changed after resource recovery'
            assert sql('SELECT count(*) FROM rsg_resource_probe').stdout.strip()==b'1','uncommitted failed write survived'
            result={'scenario':mode,'status':'PASS','original_tables_verified':len(before),'financial_evidence_fingerprints_preserved':True,'uncommitted_write_rolled_back':True,'elapsed_seconds':round(time.perf_counter()-started,3),'network_mode':'none',**extra}
            results.append(result);print(json.dumps(result),flush=True)
        finally:docker('stop',name,check=False)
    report={'status':'PASS','scope':'LOCAL_ISOLATED_PGDATA_ENOSPC_AND_CGROUP_OOM','backup_sha256':expected,'scenarios':results,'real_provider_requests':0,'real_funds_moved':False,'vps_used':False,'host_resources_exhausted':False,'production_certified':False}
    (folder/'validation.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps({'status':'PASS','folder':str(folder.relative_to(ROOT))}),flush=True);return folder

if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('durability');a=p.parse_args();drill(a.durability)
