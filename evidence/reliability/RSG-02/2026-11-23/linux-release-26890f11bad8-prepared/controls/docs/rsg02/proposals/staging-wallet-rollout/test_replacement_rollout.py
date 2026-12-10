"""Offline control-plane safety tests; no SSH, Docker or database is contacted."""
import datetime,json,pathlib,tempfile,types,unittest
from unittest.mock import patch
import replacement_rollout as control
import replacement_rollout_remote as remote

class Rollout(unittest.TestCase):
    def test_default_is_inert(self):
        with patch('subprocess.run') as run,patch('subprocess.Popen') as popen:
            control.main();run.assert_not_called();popen.assert_not_called()
    def test_no_approval_blocks_all_phases(self):
        with patch.object(control,'AUTH',control.ROOT/'docs/rsg02/ABSENT-UPGRADE-APPROVAL.json'),patch('subprocess.run') as run,patch('subprocess.Popen') as popen:
            for phase in ('backup','install','recover'):
                with self.assertRaises(FileNotFoundError):control.main(phase)
            run.assert_not_called();popen.assert_not_called()
    def test_expired_or_consumed_allowance_cannot_dispatch(self):
        with tempfile.TemporaryDirectory() as directory,patch.object(control,'RUN',pathlib.Path(directory)),patch('subprocess.run') as run:
            end=(datetime.datetime.now(datetime.timezone.utc)-datetime.timedelta(seconds=1)).isoformat()
            (control.RUN/'execution.json').write_text(json.dumps({'deadline_utc':end}))
            with self.assertRaises(AssertionError):control.reserve('install',{'approval_reference':'test'})
            (control.RUN/'execution.json').write_text(json.dumps({'deadline_utc':(datetime.datetime.now(datetime.timezone.utc)+datetime.timedelta(seconds=30)).isoformat()}))
            for n in range(1,4):(control.RUN/f'ssh-{n}-reserved.json').write_text('{}')
            with self.assertRaises(AssertionError):control.reserve('recover',{'approval_reference':'test'})
            run.assert_not_called()
    def test_loader_program_is_inert_and_compiles(self):
        binding={'source_sha256':'2'*64,'image_ids':['sha256:'+'a'*64],
            'release':{'tag':'local-only','archive_sha256':'1'*64,'archive_bytes':10,'linux_binary_sha256':'3'*64}}
        source=control.program(binding)
        with patch('subprocess.run') as run:
            exec(compile(source,'offline_prepared_remote','exec'),{'__name__':'prepared_not_executed'})
            run.assert_not_called()
    def test_production_container_is_rejected(self):
        value={'Config':{'Labels':{'com.docker.compose.project':'azums-production','com.docker.compose.service':'api'}}}
        with patch.object(remote,'call',return_value=json.dumps([value]).encode()):
            with self.assertRaises(AssertionError):remote.inspect('azums-staging-api-1')
    def test_identity_database_mounts_and_environment_cannot_change(self):
        base={'services':{'api':{'volumes':[{'source':'/private/'+key,'target':'/run/secrets/'+key,'read_only':True} for key in ('database_url','identity_key','sandbox_token')],
            'environment':{'AZUMS_ENV':'staging'}}}}
        current={'Mounts':[{'Source':row['source'],'Destination':row['target'],'RW':False} for row in base['services']['api']['volumes']],
            'Config':{'Env':['AZUMS_ENV=staging','PATH=/usr/bin']}}
        remote.same_identity_boundary(base,current)
        current['Mounts'][0]['Source']='/different/database_url'
        with self.assertRaises(AssertionError):remote.same_identity_boundary(base,current)
        current['Mounts'][0]['Source']='/private/database_url';current['Config']['Env'].append('AZUMS_NATIVE_WALLETS_ENABLED=true')
        with self.assertRaises(AssertionError):remote.same_identity_boundary(base,current)
    def test_grant_delta_has_no_financial_or_identity_authority(self):
        source=(control.HERE/'replacement_grants_delta.sql').read_text()
        grants=[line.strip() for line in source.splitlines() if line.startswith('GRANT ')]
        self.assertEqual(grants,[
            'GRANT SELECT ON public.turnkey_preparation_abandonments TO azums_staging_runtime,azums_staging_wallet_operator;',
            'GRANT INSERT ON public.turnkey_preparation_abandonments TO azums_staging_wallet_operator;'])
        self.assertNotIn('SECURITY DEFINER',source)
    def test_recovery_rejects_unknown_schema_without_service_mutation(self):
        with tempfile.TemporaryDirectory() as directory,patch.object(remote,'folder',pathlib.Path(directory)),patch.object(remote,'mark'),patch.object(remote,'sql',return_value='70'),patch.object(remote,'call') as call,patch('subprocess.run',return_value=types.SimpleNamespace(returncode=1)):
            with self.assertRaises(RuntimeError):remote.recover({},pathlib.Path(directory),{}, {'operation':'preparation69_'+'a'*32})
            call.assert_not_called()
    def test_schema68_recovery_never_retries_migration(self):
        with tempfile.TemporaryDirectory() as directory,patch.object(remote,'folder',pathlib.Path(directory)),patch.object(remote,'mark'),patch.object(remote,'save'),patch.object(remote,'sql',return_value='68'),patch.object(remote,'ready') as ready,patch.object(remote,'call') as call,patch('subprocess.run',return_value=types.SimpleNamespace(returncode=1)):
            remote.recover({},pathlib.Path(directory),{}, {'operation':'preparation69_'+'a'*32})
            self.assertEqual(call.call_count,1);self.assertIn('compose',call.call_args.args[0]);ready.assert_called_once_with([remote.OLD_IMAGE])
    def test_schema69_without_verified_image_stays_held(self):
        with tempfile.TemporaryDirectory() as directory,patch.object(remote,'folder',pathlib.Path(directory)),patch.object(remote,'mark'),patch.object(remote,'sql',return_value='69'),patch.object(remote,'call') as call,patch('subprocess.run',return_value=types.SimpleNamespace(returncode=1)):
            with self.assertRaises(AssertionError):remote.recover({},pathlib.Path(directory),{}, {'operation':'preparation69_'+'a'*32})
            call.assert_not_called()
    def test_original_projection_and_sequences_are_required(self):
        before={'tables':{'organizations':{'rows':1,'sha256':'a'},'_sqlx_migrations':{'rows':68,'sha256':'b'}},'sequences_sha256':'c'}
        after={'tables':{'organizations':{'rows':1,'sha256':'a'},'_sqlx_migrations':{'rows':69,'sha256':'new'},'new_table':{'rows':0,'sha256':'empty'}},'sequences_sha256':'c'}
        with patch.object(remote,'snapshot',return_value=after),patch.object(remote,'sql',return_value=json.dumps(before['tables']['_sqlx_migrations'])):
            remote.verify_projection(before)
            after['tables']['organizations']['sha256']='changed'
            with self.assertRaises(AssertionError):remote.verify_projection(before)
            after['tables']['organizations']['sha256']='a';after['sequences_sha256']='changed'
            with self.assertRaises(AssertionError):remote.verify_projection(before)

if __name__=='__main__':unittest.main()
