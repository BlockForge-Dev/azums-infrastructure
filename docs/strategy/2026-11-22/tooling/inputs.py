"""Hash the isolated candidate, excluding dependency caches and build outputs."""
from pathlib import Path
import hashlib,json,os
ROOT=Path(__file__).resolve().parents[4];W=ROOT/'.local/strategy/2026-11-22-correctness'
def hashes():
    result={};skip={'node_modules','.git','.output','.nitro','.tanstack','__pycache__','target'}
    for prefix in ['apps','crates','migrations','tools','sdk','infra','docs/contracts','.github','.cargo','tests/fixtures']:
        folder=W/prefix
        if not folder.exists():continue
        for current,dirs,files in os.walk(folder):
            dirs[:]=[n for n in dirs if n not in skip]
            for name in files:
                p=Path(current)/name;result[p.relative_to(W).as_posix()]=hashlib.sha256(p.read_bytes()).hexdigest()
    base=json.loads((W/'strategy-base.json').read_text())['base_source_hashes']
    for n in base:
        p=W/n
        if p.is_file() and n not in result:result[n]=hashlib.sha256(p.read_bytes()).hexdigest()
    return dict(sorted(result.items()))
def fingerprint(value):return hashlib.sha256(json.dumps(value,sort_keys=True,separators=(',',':')).encode()).hexdigest()
if __name__=='__main__':print(json.dumps({'source_sha256':fingerprint(hashes()),'files':len(hashes())}))
