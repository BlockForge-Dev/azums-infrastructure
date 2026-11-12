"""Read-only export of the known M13 test fixture pack; never actual deposit evidence."""
from pathlib import Path
from datetime import datetime,timezone
import json,os,re,subprocess,uuid
from dev_stack import ROOT,environment,compose

def main():
    fixture=json.loads((ROOT/'.local/m13-fixtures.json').read_text())
    organization=str(uuid.UUID(fixture['organization_id']))
    env=environment('local')
    statement=f"""SELECT coalesce(json_agg(json_build_object(
      'destination_id',d.id,'wallet_id',d.wallet_id,'customer_reference',d.customer_reference,
      'input',json_build_object('event_id',o.event_id,'provider_wallet_reference',d.provider_wallet_reference,
        'network_id',d.network_id,'asset_id',d.asset_id,'asset_version',d.asset_version,
        'token_identifier',d.token_identifier,'amount_raw',o.amount_raw,'account_status',o.account_status),
      'expected',json_build_object('observation_id',o.id,'destination_id',d.id,'customer_reference',d.customer_reference,
        'status',o.status,'credited',false,'source_mode','synthetic_fixture'),
      'wallet_receipt',w.receipt) ORDER BY d.customer_reference),'[]'::json)
      FROM fixture_deposit_observations o
      JOIN fixture_deposit_destinations d ON d.organization_id=o.organization_id AND d.id=o.destination_id
      JOIN customer_wallets w ON w.organization_id=d.organization_id AND w.id=d.wallet_id
      WHERE o.organization_id='{organization}' AND o.amount_raw='9007199254740993'
        AND o.account_status='fixture_funded' AND o.status='attributed_fixture'"""
    rows=json.loads(compose(env,'exec','-T','postgres','psql','-U','azums_local','-d','azums_local','-Atc',statement,capture=True).stdout)
    assert len(rows)==100 and len({r['input']['event_id'] for r in rows})==100 and len({r['customer_reference'] for r in rows})==100
    assert all(re.fullmatch(r'attribution_[0-9]{3}',r['customer_reference']) for r in rows),'only synthetic fixture references can be exported'
    assert {r['input']['asset_id'] for r in rows}=={'USDC_SOL','USDT_SOL','USDC_BASE'}
    image=subprocess.run(['docker','inspect','azums-m06-api-1','--format','{{.Image}}'],capture_output=True,check=True).stdout.decode().strip()
    public_key=(ROOT/env['AZUMS_SIGNER_KEY_DIRECTORY']/'provider_public.hex').read_text().strip()
    for row in [next(r for r in rows if r['input']['asset_id']==asset) for asset in ['USDC_SOL','USDT_SOL','USDC_BASE']]:
        check=subprocess.run(['node','tools/verify_wallet_fixture.cjs'],input=json.dumps({'receipt':row['wallet_receipt'],'provider_public_key':public_key}).encode(),capture_output=True)
        assert check.returncode==0,'public wallet receipt failed independent verification'
        request=row['wallet_receipt']['request']
        assert request['wallet_id']==row['wallet_id'] and request['customer_reference']==row['customer_reference'] and request['network_id']==row['input']['network_id']
    folder=(ROOT/os.environ.get('AZUMS_EVIDENCE_DIRECTORY','evidence/v2/m13')).resolve()
    assert folder.is_relative_to(ROOT)
    folder.mkdir(parents=True,exist_ok=True)
    out=folder/'attribution-fixture-pack.json'
    record={'milestone':'V2 M13','exported_at_utc':datetime.now(timezone.utc).isoformat(),'source':'read-only canonical persisted synthetic fixture state; not captured HTTP wire messages','runtime_image_id':image,'organization_id':organization,'fixture_count':100,'asset_distribution':{asset:sum(r['input']['asset_id']==asset for r in rows) for asset in ['USDC_SOL','USDT_SOL','USDC_BASE']},'provider_protocol_public_key':public_key,'actual_receiving_addresses':0,'actual_deposits_verified':0,'financial_credits':0,'independent_custody_certification':False,'fixtures':rows}
    out.write_text(json.dumps(record,indent=2)+'\n')
    print('PASS exported 100 canonical synthetic attribution fixtures across all three assets; sampled signed wallet mappings independently verified; no real deposits or credits.')
if __name__=='__main__':main()
