"""Run one isolated supplemental financial gate, never real provider accounts."""
from pathlib import Path
import argparse,json,os
from rsg01_baseline import ROOT,sources
def main(mode):
    assert mode in ('process','writes','streams')
    for key in list(os.environ):
        if key.upper().startswith('AZUMS_'):del os.environ[key]
    os.environ[{'process':'AZUMS_TEST_RSG_PROCESS','writes':'AZUMS_TEST_RSG_WRITES','streams':'AZUMS_TEST_RSG_STREAMS'}[mode]]='true'
    os.environ['CARGO_NET_OFFLINE']='true'
    manifest=sources()
    before=set((ROOT/'.local/commercial-qa').iterdir())
    import check_commercial_payments
    check_commercial_payments.main(focused_local=True)
    created=set((ROOT/'.local/commercial-qa').iterdir())-before;assert len(created)==1
    folder=created.pop();file={'process':'rsg01-process.json','writes':'rsg01-writes.json','streams':'rsg01-streams.json'}[mode]
    assert sources()==manifest,'source changed during supplemental acceptance'
    (folder/'rsg01-source-hashes.json').write_text(json.dumps(manifest,indent=2)+'\n')
    report=json.loads((folder/file).read_text());assert report['status']=='PASS' and report['real_provider_requests']==0 and not report['real_funds_moved']
    result={'status':'PASS','scope':'ISOLATED_LOCAL_RSG01_'+mode.upper(),'qa_run':folder.name,'report':str((folder/file).relative_to(ROOT)),'real_provider_requests':0,'pushed':False,'vps_used':False}
    (folder/'rsg01-extension-validation.json').write_text(json.dumps(result,indent=2)+'\n');print(json.dumps(result),flush=True)
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('mode',choices=['process','writes','streams']);main(p.parse_args().mode)
