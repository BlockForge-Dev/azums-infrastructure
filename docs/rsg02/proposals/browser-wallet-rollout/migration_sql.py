"""Atomic source-bound schema74->76 and grant transaction; no execution here."""
from pathlib import Path
import hashlib,json,re,zlib
from grants import combined

def atomic_upgrade(source):
    source=Path(source);paths=sorted((source/'migrations').glob('*.sql'))
    assert [int(p.name[:4]) for p in paths]==list(range(1,77))
    registry=(source/'crates/platform/src/lib.rs').read_text(encoding='utf-8')
    pattern=r'Migration::new\(\s*(75|76),\s*Cow::Borrowed\(("(?:[^"\\]|\\.)*")\),\s*MigrationType::Simple,\s*Cow::Borrowed\(include_str!\(\s*"([^"]+)"\s*\)\),\s*false,\s*\)'
    registered={int(m[0]):(json.loads(m[1]),m[2]) for m in re.findall(pattern,registry)}
    assert set(registered)=={75,76},'both transactional migration registry definitions required'
    expected=[{'version':i+1,'checksum':hashlib.sha384(p.read_bytes()).hexdigest(),'success':True} for i,p in enumerate(paths[:74])]
    encoded=json.dumps(expected,separators=(',',':')).replace("'","''")
    # Exact SQLx0.8.6 Postgres lock: 0x3d32ad9e * CRC_32_ISO_HDLC(dbname).
    # Its xact lock conflicts with SQLx's session lock on the same bigint.
    lock=0x3d32ad9e*zlib.crc32(b'azums_staging')
    sql="""BEGIN;
SET LOCAL statement_timeout='60s';
SET LOCAL lock_timeout='5s';
SET LOCAL transaction_timeout='120s';
SET LOCAL idle_in_transaction_session_timeout='30s';
DO $principal$ DECLARE safe boolean; BEGIN
 SELECT current_user='azums_staging_migrator' AND session_user='azums_staging_migrator'
  AND NOT(rolsuper OR rolcreatedb OR rolcreaterole OR rolreplication OR rolbypassrls OR rolinherit)
  AND pg_has_role(current_user,'azums_staging_owner','MEMBER') INTO safe
 FROM pg_roles WHERE rolname=current_user;
 IF NOT COALESCE(safe,false) THEN RAISE EXCEPTION 'separate restricted migrator principal required'; END IF;
 IF current_database()<>'azums_staging' THEN RAISE EXCEPTION 'exact staging database required';END IF;
END $principal$;
SET LOCAL ROLE azums_staging_owner;
SET LOCAL search_path TO public,pg_catalog;
"""+f'SELECT pg_advisory_xact_lock({lock}::bigint);\n'+"""LOCK TABLE public._sqlx_migrations IN EXCLUSIVE MODE;
DO $prefix$ DECLARE actual jsonb; BEGIN
 IF current_user<>'azums_staging_owner' OR session_user<>'azums_staging_migrator'
 OR NOT EXISTS(SELECT 1 FROM public.azums_environment WHERE singleton AND environment='staging')
 THEN RAISE EXCEPTION 'exact staging owner/session/environment required';END IF;
 SELECT COALESCE(jsonb_agg(jsonb_build_object('version',version,'checksum',encode(checksum,'hex'),'success',success) ORDER BY version),'[]'::jsonb)
 INTO actual FROM public._sqlx_migrations;
 IF actual<> '"""+encoded+"""'::jsonb THEN RAISE EXCEPTION 'exact clean source-bound74 journal required';END IF;
END $prefix$;
"""
    for version in [75,76]:
        path=paths[version-1];description,include=registered[version]
        assert ((source/'crates/platform/src')/include).resolve()==path.resolve()
        raw=path.read_bytes();text=raw.decode('utf-8')
        assert not re.search(r'(?im)^\s*(?:BEGIN|COMMIT|ROLLBACK|START\s+TRANSACTION)\s*;',text),'nested transaction boundary denied'
        sql+="SELECT set_config('azums.migration_started_at',clock_timestamp()::text,true);\n"+text+'\n'
        sql+="INSERT INTO public._sqlx_migrations(version,description,success,checksum,execution_time) VALUES("+str(version)+",'"+description.replace("'","''")+"',true,decode('"+hashlib.sha384(raw).hexdigest()+"','hex'),GREATEST(0,floor(extract(epoch FROM (clock_timestamp()-current_setting('azums.migration_started_at')::timestamptz))*1000000000)::bigint));\n"
    grants=combined(source);assert grants.count('BEGIN;')==grants.count('COMMIT;')==1
    sql+=grants.replace('BEGIN;','',1).replace('COMMIT;','',1)
    sql+="DO $final$ BEGIN IF (SELECT count(*) FROM _sqlx_migrations WHERE success)<>76 OR (SELECT max(version) FROM _sqlx_migrations)<>76 THEN RAISE EXCEPTION 'atomic76 prefix incomplete';END IF;END $final$;\nCOMMIT;\n"
    return sql
