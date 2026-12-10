"""Create isolated strategy candidate from the hash-verified RSG-02 checkpoint."""
from pathlib import Path
import json,shutil,sys
ROOT=Path(__file__).resolve().parents[4];sys.path.insert(0,str(ROOT/'tools'))
from rsg01_baseline import sources,protect_private
from rsg02_release import fingerprint,sha
def main():
    source=sources();assert fingerprint(source)=='3658a04bb63d59dc86b0d519428568567ef3942a6ea4bf7bf43663373dc7a28a'
    output=ROOT/'.local/strategy/2026-11-22-correctness';assert not output.exists();output.mkdir(parents=True);protect_private(output)
    old=ROOT/'.local/rsg02/20261121T222247Z-5e023960/wallet-linux-3658a04bb63d'
    checkpoint=json.loads((old/'checkpoint.json').read_text());assert checkpoint['source_hashes']==source
    for n,h in checkpoint['checkpoint_files_sha256'].items():
        p=old/'checkpoint'/n;assert sha(p)==h
        dest=output/n;dest.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(p,dest)
    (output/'strategy-base.json').write_text(json.dumps({'source_sha256':fingerprint(source),'base_source_hashes':source,'scope':'LOCAL_STRATEGY_CANDIDATE_ONLY','deployment_authorized':False,'provider_requests':0},indent=2)+'\n',encoding='utf-8')
    assert sources()==source
    print(json.dumps({'isolated_candidate':output.relative_to(ROOT).as_posix(),'source_files':len(source),'root_source_unchanged':True}))
if __name__=='__main__':main()
