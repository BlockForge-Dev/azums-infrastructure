"""Check compiled release artifacts against local known provider secrets; emit no secret values."""
from pathlib import Path
import argparse,io,json,tarfile,zipfile
from rsg02_release import ROOT,sha,write
def main(folder):
    folder=folder.resolve();assert folder.is_relative_to(ROOT/'.local/rsg02')
    secrets=[]
    for name in ['alchemy-staging.json','turnkey-staging.json','turnkey-customer-local.json','paystack-test.json','anchain-staging.json']:
        path=ROOT/'.local/provider-secrets'/name
        if not path.exists():continue
        data=json.loads(path.read_text())
        for field in ['api_key','secret_key','private_key_pkcs8']:
            value=data.get(field)
            if isinstance(value,str) and len(value)>=20:secrets.append(value.encode())
    assert secrets,'known local provider secrets unavailable for exposure check'
    hits=[];count=0
    def check(name,raw):
        nonlocal count
        count+=1
        if any(value in raw for value in secrets):hits.append(name)
    output=folder/'presentation-context/output'
    for path in output.rglob('*'):
        if path.is_file():check('frontend/'+path.relative_to(output).as_posix(),path.read_bytes())
    # This exact SDK archive is embedded in the API; inspect compressed members.
    with zipfile.ZipFile(folder/'checkpoint/sdk/typescript/azums-sdk.zip') as sdk:
        for name in sdk.namelist():
            if not name.endswith('/'):check('embedded-sdk/'+name,sdk.read(name))
    backend=folder/'backend-oci.tar'
    checked_backend=False
    if backend.exists():
        with tarfile.open(backend,'r') as image:
            index=json.load(image.extractfile('index.json'))
            descriptor=index['manifests'][0];manifest=json.load(image.extractfile('blobs/sha256/'+descriptor['digest'].split(':')[1]))
            for layer in manifest['layers']:
                data=image.extractfile('blobs/sha256/'+layer['digest'].split(':')[1]).read()
                with tarfile.open(fileobj=io.BytesIO(data),mode='r:*') as fs:
                    for entry in fs:
                        name=entry.name.lstrip('./')
                        if entry.isfile() and name=='usr/local/bin/azums-api':
                            check('backend/usr/local/bin/azums-api',fs.extractfile(entry).read());checked_backend=True
    report={'status':'PASS_KNOWN_SECRET_EXPOSURE_CHECK' if not hits else 'FAIL_SECRET_EXPOSURE','files_scanned':count,'frontend_checked':True,'backend_binary_checked':checked_backend,'matching_paths':hits,'secret_values_emitted':False,'scope':'Literal known provider credential exposure; not a comprehensive independent security audit','tool_sha256':sha(Path(__file__)),'provider_requests':0}
    write(folder/'artifact-secret-check.json',report);print(json.dumps(report,indent=2))
    if hits:raise SystemExit(1)
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('folder',type=Path);main(p.parse_args().folder)
