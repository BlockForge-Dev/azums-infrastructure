"""Verify published native paths/methods are registered in the actual Axum router."""
from pathlib import Path
import json,re,sys
ROOT=Path(__file__).resolve().parents[1]

def check():
    source=(ROOT/'crates/identity/src/lib.rs').read_text()
    routes={}
    pattern=r'\.route\(\s*"([^"]+)"\s*,\s*((?:get|post|put|patch|delete)\(handle\)(?:\.(?:get|post|put|patch|delete)\(handle\))*)\s*,?\s*\)'
    norm=lambda path:re.sub(r'\{[^}]+\}','{}',path)
    for path,builder in re.findall(pattern,source):routes[norm(path)]=set(re.findall(r'(get|post|put|patch|delete)\(handle\)',builder))
    spec=json.loads((ROOT/'docs/contracts/real-service.openapi.json').read_text())
    missing=[];methods=0;paths=0
    for path,operations in spec['paths'].items():
        if '/native/' not in path and '/wallet-provisioning/' not in path:continue
        paths+=1
        for method in operations:
            methods+=1
            if method not in routes.get(norm(path),set()):missing.append({'path':path,'method':method})
    result={'status':'FAIL' if missing else 'PASS','scope':'ACTUAL_AXUM_NATIVE_ROUTE_REGISTRATION','paths_checked':paths,'methods_checked':methods,'missing':missing}
    print(json.dumps(result,indent=2));return result

if __name__=='__main__':sys.exit(0 if check()['status']=='PASS' else 1)
