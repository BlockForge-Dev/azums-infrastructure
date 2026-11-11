"""Run one synthetic signer -> chain -> indexer workflow. Never a real payment."""
import argparse
import json
import time
import urllib.request
import uuid

from dev_stack import ROOT, compose, environment


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--environment', choices=['local', 'sandbox'], default='local')
    parser.add_argument('--network', choices=['solana', 'base'], default='solana')
    parser.add_argument('--asset', choices=['USDC', 'USDT'], default='USDT')
    parser.add_argument('--behavior', choices=['success', 'provider_timeout', 'chain_failed', 'reorg'], default='success')
    args = parser.parse_args()
    if args.network == 'base' and args.asset == 'USDT':
        parser.error('Base USDT is outside the fixture scope')
    env = environment(args.environment)
    credential = (ROOT/env['AZUMS_SECRET_DIRECTORY']/'lab_token').read_text().strip()
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))

    def call(path, body):
        request = urllib.request.Request('http://127.0.0.1:'+env['AZUMS_LAB_PORT']+path,
            data=json.dumps(body).encode(), headers={'Content-Type': 'application/json', 'Authorization': 'Bearer '+credential})
        with opener.open(request, timeout=10) as response:
            return json.load(response)

    identity = str(uuid.uuid4())
    intent = {'intent_id': identity, 'environment': args.environment, 'network': args.network, 'asset': args.asset,
        'sender': 'fixture_wallet_demo', 'recipient': 'fixture_wallet_treasury', 'amount_base_units': '1000000', 'behavior': args.behavior}
    marker = call('/v1/fixture/authorize', intent)['fixture_proof']
    result = call('/v1/fixture/broadcast', {'intent': intent, 'fixture_proof': marker})
    expected = {'success': 'observed,confirmed,finalized', 'provider_timeout': 'observed,unknown', 'chain_failed': 'observed,failed', 'reorg': 'observed,confirmed,invalidated'}[args.behavior]
    for _ in range(60):
        phases = compose(env, 'exec', '-T', 'postgres', 'psql', '-U', 'azums_local', '-d', 'azums_local', '-Atc',
            f"SELECT string_agg(phase,',' ORDER BY source_sequence) FROM fixture_observations WHERE intent_id='{identity}'", capture=True).stdout.decode().strip()
        if phases == expected:
            print(json.dumps({'environment': args.environment, 'network': args.network, 'asset': args.asset,
                'fixture_tx_id': result['fixture_tx_id'], 'indexed_phases': phases.split(','),
                'evidence_mode': 'simulated', 'asset_signing': False, 'mainnet_enabled': False}))
            return
        time.sleep(.25)
    raise RuntimeError('fixture indexer did not confirm the expected synthetic phases')


if __name__ == '__main__':
    main()
