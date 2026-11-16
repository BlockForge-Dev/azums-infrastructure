"""Customer-operated fixture approval helper. Never accepts real asset keys.

Protocol-only private keys stay in ignored customer directories and an ephemeral
customer CLI container. API/worker/provider containers never mount customer keys.
"""
from pathlib import Path
import argparse,json,re,subprocess,sys
from dev_stack import ROOT,environment

def customer_directory(env,name):
    if not re.fullmatch(r'[a-zA-Z0-9_-]{1,64}',name):raise ValueError('simple fixture customer name required')
    directory=(ROOT/'.local/signer-customers'/env['AZUMS_ENVIRONMENT']/name).resolve()
    assert directory.is_relative_to(ROOT)
    return directory

def init(env,name):
    folder=customer_directory(env,name);folder.mkdir(parents=True,exist_ok=True);folder.chmod(0o700)
    result=subprocess.run(['docker','run','--rm','--network','none','--user','0','--mount',f'type=bind,source={folder},target=/setup','azums-local:'+env['AZUMS_IMAGE_TAG'],'azums-signer-fixture','init-customer','/setup'],cwd=ROOT,capture_output=True,timeout=90)
    if result.returncode:raise RuntimeError('customer fixture initialization failed (private output omitted)')
    return json.loads(result.stdout)

def complete(env,name,approval,offline=False,ok=True,payout=False):
    private=customer_directory(env,name)/'customer_private.pk8'
    key_directory=ROOT/env['AZUMS_SIGNER_KEY_DIRECTORY'];token=ROOT/env['AZUMS_SECRET_DIRECTORY']/'signer_transport_token'
    command=['docker','run','--rm','-i','--network',env['AZUMS_PROJECT_NAME']+'_default',
             '--mount',f'type=bind,source={private},target=/run/customer.pk8,readonly',
             '--mount',f'type=bind,source={token},target=/run/transport-token,readonly',
             '--mount',f'type=bind,source={key_directory / "provider_public.hex"},target=/run/provider-public,readonly',
             '-e','AZUMS_ENV='+env['AZUMS_ENVIRONMENT'],'-e','AZUMS_SIGNER_FIXTURE_ENABLED=true',
             '-e','AZUMS_SIGNER_URL=http://signer-fixture:8082/',
             '-e','AZUMS_SIGNER_TRANSPORT_TOKEN_FILE=/run/transport-token',
             '-e','AZUMS_SIGNER_PUBLIC_KEY_FILE=/run/provider-public',
             'azums-local:'+env['AZUMS_IMAGE_TAG'],'azums-signer-fixture',('approve-payout-offline' if offline else 'approve-payout') if payout else ('approve-offline' if offline else 'approve')]
    result=subprocess.run(command,cwd=ROOT,input=json.dumps(approval).encode(),capture_output=True,timeout=30)
    if not ok:
        assert result.returncode!=0,'invalid customer fixture request unexpectedly succeeded'
        return None
    if result.returncode:raise RuntimeError('customer fixture approval unavailable; external outcome may be unknown (private output omitted)')
    return json.loads(result.stdout)

def treasury_proof(env,name,challenge,ok=True):
    private=customer_directory(env,name)/'customer_private.pk8'
    command=['docker','run','--rm','-i','--network','none','--mount',f'type=bind,source={private},target=/run/customer.pk8,readonly','-e','AZUMS_ENV='+env['AZUMS_ENVIRONMENT'],'-e','AZUMS_SIGNER_FIXTURE_ENABLED=true','azums-local:'+env['AZUMS_IMAGE_TAG'],'azums-signer-fixture','approve-treasury-offline']
    result=subprocess.run(command,cwd=ROOT,input=json.dumps(challenge).encode(),capture_output=True,timeout=60)
    if not ok:
        assert result.returncode!=0,'invalid treasury challenge accepted'
        return None
    assert result.returncode==0,'treasury protocol approval failed (private output omitted)'
    return json.loads(result.stdout)

def cctp_mint_proof(env,name,template,ok=True):
    private=customer_directory(env,name)/'customer_private.pk8'
    command=['docker','run','--rm','-i','--network','none','--mount',f'type=bind,source={private},target=/run/customer.pk8,readonly','-e','AZUMS_ENV='+env['AZUMS_ENVIRONMENT'],'-e','AZUMS_SIGNER_FIXTURE_ENABLED=true','azums-local:'+env['AZUMS_IMAGE_TAG'],'azums-signer-fixture','approve-cctp-mint-offline']
    result=subprocess.run(command,cwd=ROOT,input=json.dumps(template).encode(),capture_output=True,timeout=60)
    if not ok:
        assert result.returncode!=0,'invalid CCTP mint accepted'
        return None
    assert result.returncode==0,'CCTP mint protocol approval failed (private details omitted)'
    return json.loads(result.stdout)

def main():
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('--environment',choices=['local','sandbox'],default='local')
    sub=parser.add_subparsers(dest='action',required=True)
    for action in ['init','approve','approve-offline','approve-payout','approve-payout-offline','approve-treasury-offline','approve-cctp-mint-offline']:
        cmd=sub.add_parser(action);cmd.add_argument('customer')
        if action!='init':cmd.add_argument('approval_file',help='JSON approval package saved from the dashboard/API')
    args=parser.parse_args();env=environment(args.environment)
    result=init(env,args.customer) if args.action=='init' else (cctp_mint_proof(env,args.customer,json.loads(Path(args.approval_file).read_text(encoding='utf-8-sig'))) if args.action=='approve-cctp-mint-offline' else treasury_proof(env,args.customer,json.loads(Path(args.approval_file).read_text(encoding='utf-8-sig'))) if args.action=='approve-treasury-offline' else complete(env,args.customer,json.loads(Path(args.approval_file).read_text(encoding='utf-8-sig')),offline=args.action.endswith('offline'),payout=args.action.startswith('approve-payout')))
    print(json.dumps(result,indent=2))
if __name__=='__main__':main()
