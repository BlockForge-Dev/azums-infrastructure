"""Actual router/scope parity, local documentation links and deterministic SDK bindings."""
from pathlib import Path
import hashlib,json,re,subprocess,zipfile
from jsonschema import Draft202012Validator
R=Path(__file__).resolve().parents[1];spec=json.loads((R/'docs/contracts/v2-m30.openapi.json').read_text(encoding='utf-8'));source=(R/'crates/identity/src/lib.rs').read_text(encoding='utf-8')
actual={}
for block in source[source.index('pub fn router('):source.index('async fn handle(')].split('.route(')[1:]:actual[re.search(r'"([^"]+)"',block)[1]]=set(re.findall(r'\b(get|post|put|patch|delete)\(handle\)',block))
methods={'get','post','put','patch','delete'}
historical={p:set(v)&methods for p,v in spec['paths'].items()}
# M30 is an immutable fixture-era contract. Later genuine commercial routes
# have their own contract; require their exact methods instead of either
# rejecting every extension or silently ignoring undocumented routes.
commercial=json.loads((R/'docs/contracts/real-service.openapi.json').read_text(encoding='utf-8'))
public_catalog_paths={'/v1/pricing','/v1/pricing/currencies'}
extensions={p:set(v)&methods for p,v in commercial['paths'].items() if p not in historical and p not in public_catalog_paths}
assert len(extensions)==32 and extensions['/v1/internal/sections/{section}']=={'get'}
expected=historical|extensions
assert actual==expected, {'missing':sorted(expected.keys()-actual.keys()),'undocumented':sorted(actual.keys()-expected.keys()),'changed_methods':[p for p in actual.keys()&expected.keys() if actual[p]!=expected[p]]}
if '/v1/pricing' in commercial['paths']:
 assert set(commercial['paths']['/v1/pricing'])&methods=={'get'}
 assert '.route("/v1/pricing", get(proposed_pricing))' in (R/'apps/api/src/main.rs').read_text(encoding='utf-8')
 assert set(commercial['paths']['/v1/pricing/currencies'])&methods=={'get'}
 assert '.route("/v1/pricing/currencies", get(payment_currencies))' in (R/'apps/api/src/main.rs').read_text(encoding='utf-8')
ids=[op['operationId'] for ops in spec['paths'].values() for op in ops.values()];assert len(historical)==209 and len(ids)==len(set(ids))==255
scopes=set(re.findall(r'"([a-z:-]+)"',source[source.index('const KEY_SCOPES:'):source.index('const ROLES:')]));key=spec['components']['schemas']['KeyCreate']['properties']['scopes'];assert len(scopes)==27==key['maxItems'] and scopes==set(key['items']['enum']) and not {'support:write','payouts:approve','billing:write'}&scopes
def walk(v):
 if isinstance(v,dict):
  if '$ref' in v:
   assert v['$ref'].startswith('#/');node=spec
   for part in v['$ref'][2:].split('/'):node=node[part]
  for value in v.values():walk(value)
 elif isinstance(v,list):
  for value in v:walk(value)
walk(spec)
for schema in spec['components']['schemas'].values():Draft202012Validator.check_schema(schema)
for p in ['/v1/organizations/{org}/support/requests/{id}/grants','/v1/organizations/{org}/support/requests/{id}/actions']:
 assert not any('sandboxKey' in s for s in spec['paths'][p]['post']['security'])
zip_path=R/'sdk/typescript/azums-sdk.zip';before=hashlib.sha256(zip_path.read_bytes()).hexdigest()
with zipfile.ZipFile(zip_path) as z:
 assert z.testzip() is None and len(z.namelist())==13
 for name in z.namelist():
  assert name.startswith('azums-sdk/') and '..' not in name.split('/') and 'typecheck_examples' not in name
  path=R/'sdk/typescript'/name.removeprefix('azums-sdk/');assert z.read(name)==path.read_bytes().replace(b'\r\n',b'\n')
subprocess.run(['python','tools/package_v2_m30_sdk.py'],cwd=R,check=True);assert hashlib.sha256(zip_path.read_bytes()).hexdigest()==before
for name in ['tests/fixtures/legacy-web/website/index.html','tests/fixtures/legacy-web/developer/index.html']:
 text=(R/name).read_text(encoding='utf-8');assert '<html lang="en">' in text and 'name="viewport"' in text and 'Skip to content' in text
 assert not re.search(r'<script(?![^>]*\bsrc=)',text) and not re.search(r'\bonclick=',text)
print('PASS M30: 209 historical paths / 255 operations plus 32 separately contracted commercial/provider/staff identity paths and 2 explicitly checked public catalogue routes, 27 scopes and deterministic SDK bindings.')
