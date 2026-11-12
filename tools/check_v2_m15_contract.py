"""Check executable router coverage and local references for the M15 contract."""
from pathlib import Path
import json,re
ROOT=Path(__file__).resolve().parents[1]
r=json.loads((ROOT/'docs/contracts/v2-m15.openapi.json').read_text());ids=[]
def walk(v):
 if isinstance(v,dict):
  if '$ref' in v:
   assert v['$ref'].startswith('#/')
   node=r
   for part in v['$ref'][2:].split('/'):node=node[part]
  for x in v.values():walk(x)
 elif isinstance(v,list):
  for x in v:walk(x)
walk(r)
s=(ROOT/'crates/identity/src/lib.rs').read_text();actual={}
for block in s[s.index('pub fn router('):s.index('async fn handle(')].split('.route(')[1:]:
 actual[re.search(r'"([^"]+)"',block)[1]]=set(re.findall(r'\b(get|post|put|patch|delete)\(handle\)',block))
assert actual=={p:set(ops)&{'get','post','put','patch','delete'} for p,ops in r['paths'].items()}
for ops in r['paths'].values():
 for method,op in ops.items():
  if method in ['get','post','put','patch','delete']:ids.append(op['operationId'])
assert len(ids)==len(set(ids))==80 and len(actual)==66
print('PASS M15 contract: 66 paths, 80 unique operations and all local references resolve.')
