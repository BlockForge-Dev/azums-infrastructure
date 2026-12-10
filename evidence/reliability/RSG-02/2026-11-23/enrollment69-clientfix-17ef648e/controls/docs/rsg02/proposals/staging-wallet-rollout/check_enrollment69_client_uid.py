"""Reproduce Linux file-read identity locally; dummy data, network disabled."""
import json,pathlib,subprocess,uuid
import enrollment69_run as runner
PG='postgres:17@sha256:67f41722b7a8cbdb868a44a4995c846eddfdc2973bccb291ce937dce88ad5675'

def main():
    label='rsg02-client-uid-'+uuid.uuid4().hex[:10];created=False
    def run(args):return subprocess.run(args,capture_output=True,timeout=30)
    result={'status':'FAIL','provider_requests':0,'ssh_sessions':0}
    try:
        assert run(['docker','image','inspect',PG]).returncode==0
        assert run(['docker','volume','create','--label','azums.test=rsg02-client-uid',label]).returncode==0;created=True
        common=['docker','run','--pull=never','--rm','--network','none','--read-only','--memory','128m','--cpus','0.25','--pids-limit','64','--mount','type=volume,source='+label+',target=/lab']
        initialize=run(common+['--entrypoint','sh',PG,'-c','printf dummy-local-test-value >/lab/database_url; chown 10001:10001 /lab/database_url; chmod 0400 /lab/database_url'])
        assert initialize.returncode==0
        denied=run(common+['--cap-drop','ALL','--entrypoint','sh',PG,'-c','cat /lab/database_url'])
        allowed=run(common+['--cap-drop','ALL','--user','10001:10001','--entrypoint','sh',PG,'-c','cat /lab/database_url'])
        assert denied.returncode!=0 and not denied.stdout
        assert allowed.returncode==0 and allowed.stdout==b'dummy-local-test-value'
        result.update(status='PASS_LOCAL_LINUX_UID_FILE_ACCESS_REPRODUCTION',root_without_capabilities_cannot_read_owner_only_file=True,exact_uid10001_can_read=True,real_secrets_used=False,network='none')
    finally:
        if created:
            check=run(['docker','volume','inspect',label]);assert check.returncode==0
            assert json.loads(check.stdout)[0]['Labels']['azums.test']=='rsg02-client-uid'
            assert run(['docker','volume','rm',label]).returncode==0
        output=runner.BASE/'enrollment69-client-uid-reproduction.json';assert not output.exists();runner.save(output,result)
        print(json.dumps(result),flush=True)

if __name__=='__main__':main()
