"""Local-only bounded setup-session candidate. Never edits installed source73."""
import hashlib,json,pathlib,shutil
ROOT=pathlib.Path(__file__).resolve().parents[4]
HERE=pathlib.Path(__file__).resolve().parent
BASE=ROOT/'.local/rsg02/20261121T222247Z-5e023960/setup-session-local'
SOURCE=BASE/'source'
PRIOR=ROOT/'.local/rsg02/20261121T222247Z-5e023960/unused-native-preparation-local'

def manifest():
    names=set(json.loads((BASE/'base-source-hashes.json').read_text()))|{'migrations/0074_bounded_native_setup_sessions.sql'}
    return {n:hashlib.sha256((SOURCE/n).read_bytes()).hexdigest() for n in sorted(names)}

def main():
    assert not BASE.exists(),'Preserve every previous candidate'
    BASE.mkdir();SOURCE.mkdir()
    before=json.loads((PRIOR/'source-hashes.json').read_text())
    for name,digest in before.items():
        old=PRIOR/'source'/name;assert hashlib.sha256(old.read_bytes()).hexdigest()==digest
        target=SOURCE/name;target.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(old,target)
    (BASE/'base-source-hashes.json').write_text(json.dumps(before,indent=2),encoding='utf-8')
    shutil.copyfile(HERE/'0074_bounded_native_setup_sessions.sql',SOURCE/'migrations/0074_bounded_native_setup_sessions.sql')
    path=SOURCE/'crates/platform/src/lib.rs';text=path.read_text(encoding='utf-8');anchor='        ]),\n        ..Migrator::DEFAULT';assert text.count(anchor)==1
    text=text.replace(anchor,'''            Migration::new(
                74,
                Cow::Borrowed("bounded unused native setup preparations; one global creation claim"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!("../../../migrations/0074_bounded_native_setup_sessions.sql")),
                false,
            ),
'''+anchor);path.write_text(text,encoding='utf-8')
    path=SOURCE/'crates/platform/src/database.rs';text=path.read_text(encoding='utf-8');anchor='        "turnkey_native_unused_preparation_reviews",';assert text.count(anchor)==1
    text=text.replace(anchor,anchor+'\n        "turnkey_native_setup_sessions",\n        "turnkey_native_setup_preparations",');path.write_text(text,encoding='utf-8')
    path=SOURCE/'infra/rsg02/staging-database-roles.grants.sql';text=path.read_text(encoding='utf-8').replace('all 73 migrations','all 74 migrations').replace('<>73','<>74')
    text+='\nGRANT SELECT,INSERT ON public.turnkey_native_setup_sessions,public.turnkey_native_setup_preparations TO azums_staging_wallet_operator;\n';path.write_text(text,encoding='utf-8')
    old=ROOT/'docs/rsg02/proposals/staging-wallet-rollout/native_create_capsule.py'
    text=old.read_text(encoding='utf-8');assert text.count('/native-stamp-completion-local\'')==1
    text=text.replace('/native-stamp-completion-local\'','/setup-session-local\'')
    (HERE/'native_create_capsule.py').write_text(text,encoding='utf-8')
    result=manifest();(BASE/'source-hashes-before-format.json').write_text(json.dumps(result,indent=2),encoding='utf-8')
    print(json.dumps({'status':'LOCAL_SETUP_SESSION_CANDIDATE_ONLY','files':len(result),'provider_queries':0,'staging_changed':False}))

if __name__=='__main__':main()
