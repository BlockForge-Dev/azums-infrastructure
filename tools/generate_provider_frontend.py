"""Generate native wallet/currency wire types from the published Rust contract."""
from pathlib import Path
import json, hashlib, sys
from generate_frontend_contract import wire
from provider_frontend_contract import paths
from staff_frontend_contract import paths as staff_paths
from integrations_frontend_contract import paths as integration_paths
from website_frontend_contract import paths as website_paths
from workflows_frontend_contract import paths as workflow_paths
ROOT=Path(__file__).resolve().parents[1]

def generate():
    raw=(ROOT/'docs/contracts/real-service.openapi.json').read_text(encoding='utf-8').replace('\r\n','\n')
    spec=json.loads(raw)
    lines=['// Generated from docs/contracts/real-service.openapi.json. Do not edit.',
           'export const providerContractSha256 = '+json.dumps(hashlib.sha256(raw.encode()).hexdigest())+';',
           'export const identityKeyScopes = '+json.dumps(spec['paths']['/v1/organizations/{org}/keys']['post']['requestBody']['content']['application/json']['schema']['properties']['scopes']['items']['enum'])+' as const;',
           'export interface ProviderOperations {']
    for path in {**paths(), **staff_paths(), **integration_paths(), **website_paths(), **workflow_paths()}:
        for method,op in spec['paths'][path].items():
            response=next(value['content']['application/json']['schema'] for code,value in op['responses'].items() if code.startswith('2') and 'content' in value)
            request=op.get('requestBody',{}).get('content',{}).get('application/json',{}).get('schema')
            lines.append('  '+json.dumps(op['operationId'])+': { response: '+wire(response)+'; request: '+(wire(request) if request else 'never')+' };')
    return '\n'.join(lines+['}',''])

output=ROOT/'apps/web/src/api/provider-generated.ts'
if '--check' in sys.argv:
    assert output.read_text(encoding='utf-8')==generate(),'Provider frontend wire types need regeneration'
else:output.write_text(generate(),encoding='utf-8',newline='\n')
