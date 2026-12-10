"""Isolate the audited schema-69 source for a no-dispatch registration restart."""
import json,pathlib,shutil
import validate_replacement_local as base

ROOT=base.ROOT;BASE=base.approved.BASE/'registration-reopen-local';SOURCE=BASE/'source'

def main():
    manifest=base.manifest();assert base.approved.f.fingerprint(manifest)=='26890f11bad8a1f7e6ae6fe3997ae6f73e222b656c4cfb73602a7936ca39b702'
    assert not BASE.exists();BASE.mkdir();base.approved.f.backup.protect_private(BASE)
    for name,digest in manifest.items():
        target=SOURCE/name;target.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(base.SOURCE/name,target)
        assert base.approved.f.sha(target)==digest
    base.approved.f.controller.save(BASE/'base-source-hashes.json',manifest)
    base.approved.f.controller.save(BASE/'authorization.json',{'user_request':'reopen it then','standing_instruction':'Continue recommended routine wallet work without repeated document approvals','scope':'One case-bound expired unsigned registration restart; local implementation and validation first. Preserve all old records and financial/custody invariants.','provider_queries':0,'ssh_sessions':0,'deployed':False,'wallet_created':False})
    print(json.dumps({'status':'PASS_SCHEMA69_ISOLATED_FOR_REGISTRATION_REOPEN','source':str(SOURCE),'files':len(manifest),'provider_queries':0}))

if __name__=='__main__':main()
