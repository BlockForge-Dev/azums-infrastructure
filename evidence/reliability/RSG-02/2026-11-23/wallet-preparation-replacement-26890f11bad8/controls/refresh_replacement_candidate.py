"""Finish the isolated candidate and bind required legacy compile inputs."""
import argparse,json,re,shutil
import validate_replacement_local as gate

def main(bind_only=False):
    root,base,source=gate.ROOT,gate.BASE,gate.SOURCE
    original=json.loads((base/'base-source-hashes.json').read_text())
    assert gate.approved.f.sources()==original
    for template,target in ([] if bind_only else [
        ('0069_unused_preparation_replacement.sql','migrations/0069_unused_preparation_replacement.sql'),
        ('preparation_replacement.rs','crates/identity/src/wallet_continuation/preparation_replacement.rs')]):
        shutil.copyfile(gate.approved.HERE/template,source/target)
    supplement={}
    for relative in sorted(original):
        if not relative.endswith('.rs'):continue
        for match in re.finditer(r'include_(?:str|bytes)!\s*\(\s*"([^"]+)"',(source/relative).read_text()):
            target=((source/relative).parent/match.group(1)).resolve()
            assert target.is_relative_to(source)
            name=target.relative_to(source).as_posix()
            if name in original or name=='migrations/0069_unused_preparation_replacement.sql':continue
            assert name.startswith('tests/fixtures/legacy-web/'),name
            target.parent.mkdir(parents=True,exist_ok=True)
            if not target.exists():shutil.copyfile(root/name,target)
            assert gate.approved.f.sha(root/name)==gate.approved.f.sha(target)
            supplement[name]=gate.approved.f.sha(target)
    assert len(supplement)==11
    gate.approved.f.controller.save(base/'compile-supplement.json',supplement)
    assert gate.approved.f.sources()==original
    print(json.dumps({'status':'ISOLATED_COMPILE_INPUTS_BOUND','supplemental_files':len(supplement),'accepted_source_unchanged':True}))

if __name__=='__main__':
    parser=argparse.ArgumentParser();parser.add_argument('--bind-only',action='store_true');main(parser.parse_args().bind_only)
