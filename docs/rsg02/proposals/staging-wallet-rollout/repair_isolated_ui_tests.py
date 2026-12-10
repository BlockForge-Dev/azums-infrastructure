"""Repair only the new local test typing and copy its exact contract dependency."""
import pathlib,shutil
from patch_isolated_wallet_ui import ROOT,WEB
def main():
    paths=[pathlib.Path(__file__).with_name('native-wallet-continuation.test.tsx'),WEB/'src/components/connected/native-wallet-continuation.test.tsx']
    for path in paths:
        value=path.read_text(encoding='utf-8').replace('key?:string}', 'key:string|undefined}').replace('key?: string }','key: string | undefined }').replace('name:"Continue",exact:true','name:"Continue"').replace('name: "Continue", exact: true','name: "Continue"')
        path.write_text(value,encoding='utf-8',newline='\n')
    # Keep the existing source import unchanged. The isolated copy has fewer
    # parent directories, so retain its one relative read dependency privately.
    source=ROOT/'docs/contracts/real-service.openapi.json'
    dest=WEB.parents[1]/'docs/contracts/real-service.openapi.json';dest.parent.mkdir(parents=True,exist_ok=True)
    assert not dest.exists() or dest.read_bytes()==source.read_bytes()
    if not dest.exists():shutil.copyfile(source,dest)
    assert dest.read_bytes()==source.read_bytes()
    for name in ['crates/identity/config/pricing-proposed-v1.json','evidence/v2/m30/developer-scenarios.json']:
        source=ROOT/name;destination=WEB.parents[1]/name;destination.parent.mkdir(parents=True,exist_ok=True)
        assert not destination.exists() or destination.read_bytes()==source.read_bytes()
        if not destination.exists():shutil.copyfile(source,destination)
        assert destination.read_bytes()==source.read_bytes()
    print({'isolated_contract_copy':str(dest.relative_to(ROOT)),'root_application_modified':False})
if __name__=='__main__':main()
