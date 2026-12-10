"""Read-only whole-source inventory and isolated strategy baseline. No network."""
from pathlib import Path
import hashlib,json,re,sys
ROOT=Path(__file__).resolve().parents[4]
sys.path.insert(0,str(ROOT/'tools'))
from rsg01_baseline import sources
from rsg02_release import fingerprint
OUT=ROOT/'docs/strategy/2026-11-22'
def digest(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def main():
    before=sources();assert fingerprint(before)=='3658a04bb63d59dc86b0d519428568567ef3942a6ea4bf7bf43663373dc7a28a'
    binding=json.loads((ROOT/'docs/rsg02/staging-wallet-foundation-review-binding.json').read_text(encoding='utf-8'))
    assert binding['staging_execution_approval'] is None and binding['provider_use_approval'] is None
    packet=ROOT/binding['evidence_packet'];assert digest(packet/'index.json')==binding['evidence_index_sha256']
    assert all(digest(packet/n)==h for n,h in json.loads((packet/'index.json').read_text()).items())
    inventory={};declarations={};tests={};models={}
    for name,h in before.items():
        p=ROOT/name;raw=p.read_bytes();assert hashlib.sha256(raw).hexdigest()==h
        try:text=raw.decode('utf-8')
        except UnicodeDecodeError:text=''
        inventory[name]={'sha256':h,'bytes':len(raw),'lines':len(text.splitlines()),'text_decoded':bool(text),'review':'whole-file inventory; focused semantic review tracked separately'}
        if name.endswith(('.rs','.ts','.tsx','.py','.mjs','.cjs')):
            declarations[name]=[{'line':i,'declaration':line.strip()[:200]} for i,line in enumerate(text.splitlines(),1) if re.match(r'\s*(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?(?:fn|struct|enum|trait|class|export (?:async )?function|export (?:const|type|interface)|def)\s',line)]
            tests[name]=re.findall(r'(?:fn\s+|(?:test|it)\(\s*[\'\"])([A-Za-z0-9_ .:-]+)',text) if ('test' in name or '#[test]' in text or '#[tokio::test]' in text) else []
        if name.endswith('.sql'):
            models[name]=re.findall(r'CREATE\s+(?:TABLE|VIEW)\s+(?:IF\s+NOT\s+EXISTS\s+)?(?:public\.)?([A-Za-z0-9_]+)',text,re.I)
    spec=json.loads((ROOT/'docs/contracts/real-service.openapi.json').read_text())
    operations=[]
    for path,item in spec['paths'].items():
        for method,v in item.items():
            if method not in ('get','post','put','patch','delete','head'):continue
            operations.append({'method':method.upper(),'path':path,'operation_id':v.get('operationId'),'security':v.get('security',spec.get('security',[])),'request':v.get('requestBody'),'responses':v.get('responses',{})})
    text=(ROOT/'sdk/typescript/src/operations.ts').read_text();sdk,_=json.JSONDecoder().raw_decode(text[text.index('{'):])
    native=json.loads((ROOT/'apps/web/src/api/native-contract.json').read_text())
    routes=[n for n in inventory if n.startswith('apps/web/src/routes/')]
    report={'status':'PASS_READONLY_INVENTORY_AND_RSG02_BINDING','source_sha256':fingerprint(before),'source_files':len(before),'text_lines':sum(x['lines'] for x in inventory.values()),'file_inventory':inventory,'declarations':declarations,'test_inventory':{k:v for k,v in tests.items() if v},'database_objects_by_migration':models,'operations':operations,'sdk_operation_ids':list(sdk),'native_operation_ids':list(native),'native_missing_from_sdk':[n for n in native if n not in sdk],'frontend_route_files':routes,'rsg02_binding':binding,'new_ssh_sessions':0,'provider_requests':0,'deployment_authorized':False,'limits':['Reads every manifest input in full and indexes text; this is not a claim that every line received independent manual semantic/security review.','Focused source review and tested observations are distinguished in the assessment.','Local records do not independently prove current remote host state.']}
    assert sources()==before
    (OUT/'audit-source-inventory.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
    print(json.dumps({k:report[k] for k in ['status','source_sha256','source_files','text_lines']},indent=2))
    print(json.dumps({'openapi_operations':len(operations),'sdk_operations':len(sdk),'native_operations':len(native),'native_missing_from_sdk':len(report['native_missing_from_sdk']),'routes':len(routes)},indent=2))
if __name__=='__main__':main()
