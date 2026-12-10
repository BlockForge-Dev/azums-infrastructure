"""Apply reviewed templates only inside the isolated, approved local candidate."""
import json
import shutil
import enrollment_run as approved


def main():
    approved.verify()
    folder = approved.BASE / "preparation-replacement-local"
    authorization = json.loads((folder / "authorization.json").read_text())
    assert authorization["status"] == "APPROVED_LOCAL_PREPARATION_REPLACEMENT_REPAIR_ONLY"
    assert approved.f.sha(approved.ROOT / authorization["request"]) == authorization["request_sha256"]
    source = folder / "source"
    assert not (folder / "applied.json").exists()
    baseline = json.loads((folder / "base-source-hashes.json").read_text())
    assert all(approved.f.sha(source / p) == sha for p, sha in baseline.items())

    def replace(relative, old, new):
        path = source / relative
        text = path.read_text(encoding="utf-8")
        assert text.count(old) == 1, relative
        path.write_text(text.replace(old, new), encoding="utf-8", newline="\n")

    shutil.copyfile(approved.HERE / "0069_unused_preparation_replacement.sql", source / "migrations/0069_unused_preparation_replacement.sql")
    shutil.copyfile(approved.HERE / "preparation_replacement.rs", source / "crates/identity/src/wallet_continuation/preparation_replacement.rs")
    replace("crates/identity/src/wallet_continuation.rs", "mod tests;",
            "mod tests;\n\nmod preparation_replacement;\npub(super) async fn replace_preparation(pool: &PgPool, config: &Config, path: &Path) -> std::result::Result<(), &'static str> {\n    preparation_replacement::authorize(pool, config, path).await\n}\n")
    replace("crates/identity/src/provider_oneoff.rs", '        Some("continuation-authorize") if args.len() == 2 => {',
            '        Some("continuation-replace-preparation") if args.len() == 2 => {\n            super::wallet_continuation::replace_preparation(pool, config, Path::new(&args[1])).await\n        }\n        Some("continuation-authorize") if args.len() == 2 => {')
    replace("crates/platform/src/lib.rs", "        ]),\n        ..Migrator::DEFAULT",
            '''            Migration::new(
                69, Cow::Borrowed("case bound unused preparation replacement"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!("../../../migrations/0069_unused_preparation_replacement.sql")), false,
            ),
        ]),
        ..Migrator::DEFAULT''')
    for relative in ("crates/platform/src/database.rs", "crates/identity/src/local_financial_system/database_authority.rs"):
        replace(relative, '        "turnkey_continuation_intents",',
                '        "turnkey_continuation_intents",\n        "turnkey_preparation_abandonments",')
    grant = source / "infra/rsg02/staging-database-roles.grants.sql"
    text = grant.read_text().replace("all 68 migrations", "all 69 migrations").replace("<>68", "<>69")
    text += "\nGRANT SELECT ON public.turnkey_preparation_abandonments TO azums_staging_runtime,azums_staging_wallet_operator;\nGRANT INSERT ON public.turnkey_preparation_abandonments TO azums_staging_wallet_operator;\n"
    grant.write_text(text, encoding="utf-8", newline="\n")
    check = source / "tools/check_database_authority.py"
    text = check.read_text().replace("len(migrations)==68", "len(migrations)==69").replace("b'68'", "b'69'").replace("version=68", "version=69")
    check.write_text(text, encoding="utf-8", newline="\n")
    assert approved.f.sources() == baseline, "accepted source changed"
    approved.f.controller.save(folder / "applied.json", {"status": "APPLIED_ISOLATED_LOCAL_ONLY", "provider_requests": 0,
        "deployed": False, "accepted_source_unchanged": True})
    print(json.dumps({"status": "APPLIED_ISOLATED_LOCAL_ONLY", "source": str(source)}))


if __name__ == "__main__": main()
