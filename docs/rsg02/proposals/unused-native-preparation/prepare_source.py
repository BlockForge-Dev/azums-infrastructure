"""Wire an isolated schema73 candidate; never change accepted source72."""
import hashlib
import json
import pathlib
import shutil

ROOT=pathlib.Path(__file__).resolve().parents[4]
HERE=pathlib.Path(__file__).resolve().parent
BASE=ROOT/'.local/rsg02/20261121T222247Z-5e023960/unused-native-preparation-local'
SOURCE=BASE/'source'


def manifest():
    names=set(json.loads((BASE/'base-source-hashes.json').read_text()))|{'migrations/0073_unused_native_preparation.sql'}
    return {n:hashlib.sha256((SOURCE/n).read_bytes()).hexdigest() for n in sorted(names)}


def replace(name,old,new):
    path=SOURCE/name;text=path.read_text();assert text.count(old)==1,(name,old)
    path.write_text(text.replace(old,new),encoding='utf-8')


def main():
    assert not (SOURCE/'migrations/0073_unused_native_preparation.sql').exists()
    shutil.copyfile(HERE/'0073_unused_native_preparation.sql',SOURCE/'migrations/0073_unused_native_preparation.sql')
    replace('crates/platform/src/lib.rs','        ]),\n        ..Migrator::DEFAULT', '''            Migration::new(
                73,
                Cow::Borrowed("one reviewed unused native preparation replacement"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!("../../../migrations/0073_unused_native_preparation.sql")),
                false,
            ),
        ]),
        ..Migrator::DEFAULT''')
    replace('crates/platform/src/database.rs','        "turnkey_native_provider_replies",','        "turnkey_native_provider_replies",\n        "turnkey_native_unused_preparation_reviews",')
    path=SOURCE/'infra/rsg02/staging-database-roles.grants.sql'
    text=path.read_text().replace('all 72 migrations','all 73 migrations').replace('<>72','<>73')
    text+='\nGRANT SELECT,INSERT ON public.turnkey_native_unused_preparation_reviews TO azums_staging_wallet_operator;\n'
    path.write_text(text,encoding='utf-8')
    result=manifest()
    (BASE/'candidate-source-hashes.json').write_text(json.dumps(result,indent=2))
    print(json.dumps({'status':'LOCAL_SCHEMA73_CANDIDATE_WIRED','files':len(result),'provider_calls':0,'staging_changed':False}))


if __name__=='__main__':main()
