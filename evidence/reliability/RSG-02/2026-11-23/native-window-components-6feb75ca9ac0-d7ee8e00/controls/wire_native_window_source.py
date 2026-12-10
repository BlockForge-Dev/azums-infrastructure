"""Local candidate only. Never edits accepted source71 or accesses a service."""
from pathlib import Path
import shutil

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
BASE = ROOT / '.local/rsg02/20261121T222247Z-5e023960/native-stamp-completion-local'
SOURCE = BASE / 'source'


def edit(name, old, new):
    p = SOURCE / name
    text = p.read_text()
    assert text.count(old) == 1, (name, old[:70])
    p.write_text(text.replace(old, new))


def main():
    assert ROOT == Path('C:/Users/hp/God') and SOURCE.is_relative_to(ROOT / '.local')
    assert (BASE / 'scope.json').exists()
    shutil.copyfile(HERE / 'native_device_window.rs', SOURCE / 'crates/identity/src/native_device_window.rs')
    shutil.copyfile(HERE / 'native_stamp_window.sql', SOURCE / 'migrations/0072_native_device_window.sql')
    edit('crates/identity/src/lib.rs', 'mod manual_reconciliation;', 'mod manual_reconciliation;\nmod native_device_window;')
    edit('crates/identity/src/provider_oneoff.rs', '    match args.first().map(String::as_str) {', '''    if args.first().is_some_and(|s|s.starts_with("native-window-")) {
        return super::native_device_window::run(pool,config,&args).await;
    }
    match args.first().map(String::as_str) {''')
    edit('crates/identity/src/manual_wallets.rs', '    // An enrollment already bound to an armed attempt', '''    db::query("UPDATE turnkey_native_device_windows SET state=CASE WHEN dispatch_attempts=0 THEN 'expired' ELSE 'unknown' END,closed_at=clock_timestamp(),closure_sha256=request_sha256 WHERE closed_at IS NULL AND expires_epoch<=floor(extract(epoch FROM clock_timestamp()))")
        .execute(&mut *tx).await.map_err(|_|"native timeout closure unavailable")?;
    // An enrollment already bound to an armed attempt''')
    edit('crates/platform/src/lib.rs', '        ]),\n        ..Migrator::DEFAULT', '''            Migration::new(
                72,
                Cow::Borrowed("isolated native device submission window"),
                MigrationType::Simple,
                Cow::Borrowed(include_str!("../../../migrations/0072_native_device_window.sql")),
                false,
            ),
        ]),
        ..Migrator::DEFAULT''')
    edit('crates/platform/src/database.rs', '        "turnkey_registration_reopens",', '''        "turnkey_registration_reopens",
        "turnkey_device_request_dispositions",
        "turnkey_native_provider_replies",''')
    p = SOURCE / 'infra/rsg02/staging-database-roles.grants.sql'
    text = p.read_text().replace('all 71 migrations', 'all 72 migrations').replace('<>71', '<>72')
    text += '''
GRANT SELECT ON public.turnkey_device_request_dispositions,public.turnkey_native_device_windows,
 public.turnkey_native_provider_replies TO azums_staging_runtime,azums_staging_wallet_operator;
GRANT INSERT ON public.turnkey_device_request_dispositions,public.turnkey_native_device_windows,
 public.turnkey_native_provider_replies TO azums_staging_wallet_operator;
GRANT UPDATE(id) ON public.turnkey_device_request_dispositions,public.turnkey_native_device_windows TO azums_staging_wallet_operator;
GRANT UPDATE(state,dispatch_attempts,reserved_at,dispatch_started_at,provider_activity,closed_at,closure_sha256)
 ON public.turnkey_native_device_windows TO azums_staging_wallet_operator;
GRANT UPDATE(state,closed_at,closure_sha256) ON public.turnkey_native_device_windows TO azums_staging_runtime;
'''
    p.write_text(text)
    edit('crates/identity/src/manual_reconciliation.rs', '''    if config.environment != "staging" {
        return Err("manual reconciliation is staging-only");
    }
    let attempt = Uuid::parse_str(id).map_err(|_| "original attempt required")?;''', '''    run_inner(pool,config,id,activity_id,None).await
}
pub(super) async fn run_with_window(pool:&PgPool,config:&Config,window:Uuid,activity_id:&str)->std::result::Result<(), &'static str>{
    let original:Uuid=db::query_scalar("SELECT attempt_id FROM turnkey_native_device_windows WHERE id=$1 AND dispatch_attempts=1 AND dispatch_started_at IS NOT NULL AND state IN ('submitting','unknown','completed')").bind(window).fetch_one(pool).await.map_err(|_|"original consumed native window required")?;
    run_inner(pool,config,&original.to_string(),activity_id,Some(window)).await
}
async fn run_inner(pool:&PgPool,config:&Config,id:&str,activity_id:&str,window:Option<Uuid>)->std::result::Result<(), &'static str>{
    if config.environment != "staging" {
        return Err("manual reconciliation is staging-only");
    }
    let attempt = Uuid::parse_str(id).map_err(|_| "original attempt required")?;''')
    edit('crates/identity/src/manual_reconciliation.rs', '    let (child, wallet, device_sha) = activity(', '''    let (effective_armed,effective_expires)=if let Some(w)=window {
        db::query_as::<_,(i64,i64)>("SELECT issued_epoch*1000,expires_epoch*1000 FROM turnkey_native_device_windows WHERE id=$1 AND attempt_id=$2 AND dispatch_attempts=1 AND dispatch_started_at IS NOT NULL AND state IN ('submitting','unknown')").bind(w).bind(attempt).fetch_one(pool).await.map_err(|_|"original native window required")?
    }else{(row.try_get("armed_epoch").map_err(|_|"window missing")?,row.try_get("expires_epoch").map_err(|_|"window missing")?)};
    let (child, wallet, device_sha) = activity(''')
    edit('crates/identity/src/manual_reconciliation.rs', '''        row.try_get("armed_epoch").map_err(|_| "window missing")?,
        row.try_get("expires_epoch").map_err(|_| "window missing")?,''', '''        effective_armed,
        effective_expires,''')
    edit('crates/identity/src/manual_reconciliation.rs', 'device_evidence_sha256) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9::text::jsonb,$10,$11)', 'device_evidence_sha256,device_window_id) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9::text::jsonb,$10,$11,$12)')
    edit('crates/identity/src/manual_reconciliation.rs', '.bind(device_sha).execute(&mut *tx)', '.bind(device_sha).bind(window).execute(&mut *tx)')
    edit('crates/identity/src/manual_reconciliation.rs', '    // Unknown remains historically unknown;', '''    if let Some(w)=window {
        db::query("UPDATE turnkey_native_device_windows SET state='completed',provider_activity=$2,closed_at=clock_timestamp(),closure_sha256=$3 WHERE id=$1 AND state='submitting' AND closed_at IS NULL").bind(w).bind(aid).bind(&response_sha).execute(&mut *tx).await.map_err(|_|"native result closure unavailable")?;
    }
    // Unknown remains historically unknown;''')
    print('LOCAL_CANDIDATE_72_WIRED_NO_SERVICES_ACCESSED')


if __name__ == '__main__':
    main()
