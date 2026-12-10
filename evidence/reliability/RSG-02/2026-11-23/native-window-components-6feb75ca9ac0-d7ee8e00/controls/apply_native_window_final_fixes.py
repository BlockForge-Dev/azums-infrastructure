"""Final local candidate fix only, after prior validation has finished."""
import shutil
from wire_native_window_source import HERE, SOURCE


def main():
    shutil.copyfile(HERE / 'native_stamp_window.sql', SOURCE / 'migrations/0072_native_device_window.sql')
    p = SOURCE / 'crates/platform/src/database.rs'
    text = p.read_text()
    needle = '    if matches!(access, Access::Runtime) {\n        let denied:bool='
    assert text.count(needle) == 1
    text = text.replace(needle, '''    let native_safe:bool=sqlx::query_scalar("SELECT NOT (pg_catalog.has_table_privilege(current_user,'public.turnkey_native_device_windows','DELETE') OR pg_catalog.has_table_privilege(current_user,'public.turnkey_native_device_windows','TRUNCATE') OR pg_catalog.has_table_privilege(current_user,'public.turnkey_native_device_windows','TRIGGER') OR ($1 AND pg_catalog.has_table_privilege(current_user,'public.turnkey_native_device_windows','INSERT')))")
        .bind(matches!(access,Access::Runtime)).fetch_one(pool).await.map_err(|_|"native window role verification unavailable")?;
    if !native_safe {return Err("native window history requires bounded separate authority");}
    if matches!(access,Access::Runtime) {
        for column in ["id","attempt_id","disposition_id","enrollment_id","organization_id","owner_id","provider_parent","native_origin","intent_sha256","registration_sha256","root_credential_sha256","transport_evidence_sha256","founder_decision_sha256","request_document","request_sha256","issued_epoch","expires_epoch","dispatch_attempts","reserved_at","dispatch_started_at","provider_activity","created_at"] {
            let denied:bool=sqlx::query_scalar("SELECT NOT pg_catalog.has_column_privilege(current_user,'public.turnkey_native_device_windows',$1,'UPDATE')").bind(column).fetch_one(pool).await.map_err(|_|"native runtime column authority unavailable")?;
            if !denied {return Err("ordinary services cannot arm or dispatch a native device window");}
        }
    }
    if matches!(access, Access::Runtime) {
        let denied:bool=''')
    p.write_text(text)
    p = SOURCE / 'crates/identity/src/provider_oneoff.rs'
    text = p.read_text()
    old = '''//! Private staging operator fence. This module cannot create a Turnkey policy,
//! credential, wallet, activity, signature or transaction. Device submission is
//! separate and must consume the original reservation first.'''
    assert old in text
    p.write_text(text.replace(old, '''//! Private staging operator fence. Preparation/readback never submit.
//! Separately enabled native-window commands alone forward a device-approved
//! frozen unfunded creation after a committed single-use dispatch claim.
//! No reusable policy/credential, transaction signing or funds authority.'''))
    print('FINAL_LOCAL_NATIVE_WINDOW_FIXES_APPLIED_NO_SERVICE_ACCESS')


if __name__ == '__main__':
    main()
