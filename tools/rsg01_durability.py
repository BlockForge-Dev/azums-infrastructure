"""Bounded PostgreSQL crash/storage/backup drills; validated disposable QA only."""
from pathlib import Path
import argparse
import hashlib
import json
import re
import secrets
import socket
import subprocess
import time
import uuid
import psycopg2
from rsg01_baseline import protect_private

ROOT = Path(__file__).resolve().parents[1]
USER = "azums_commercial_qa"


def command(args, **kwargs):
    return subprocess.run(args, check=True, **kwargs)


def drill(run):
    assert re.fullmatch(r"[a-f0-9]{12}", run)
    source_folder = ROOT/".local/commercial-qa"/run
    accepted = json.loads((source_folder/"validation.json").read_text())
    assert accepted["status"] == "PASS" and accepted["real_provider_requests"] == 0
    source = "azums-commercial-qa-"+run
    label = command(["docker", "inspect", "--format", '{{index .Config.Labels "azums.test"}}', source], capture_output=True, text=True).stdout.strip()
    assert label == "commercial"
    image = re.findall(r"^\s*image:\s*(postgres:\S+@sha256:[0-9a-f]{64})\s*$", (ROOT/"compose.yaml").read_text(), re.M)[0]
    folder = ROOT/".local/rsg01"/("durability-"+uuid.uuid4().hex[:12]); folder.mkdir(parents=True)
    protect_private(folder)
    password = secrets.token_hex(32); (folder/"password").write_text(password)
    with socket.socket() as s: s.bind(("127.0.0.1",0)); port=s.getsockname()[1]
    target = "azums-rsg01-durability-"+uuid.uuid4().hex[:12]
    facts = []
    def sql(statement, params=(), autocommit=True, database=USER):
        c=psycopg2.connect(host="127.0.0.1",port=port,user=USER,password=password,dbname=database,connect_timeout=3)
        try:
            c.autocommit=autocommit
            with c.cursor() as cur:
                cur.execute(statement,params)
                return cur.fetchall() if cur.description else []
        finally:c.close()
    def ready(container):
        for _ in range(100):
            if subprocess.run(["docker","exec",container,"pg_isready","-h","127.0.0.1","-U",USER,"-d",USER],capture_output=True).returncode==0:return
            time.sleep(.2)
        raise RuntimeError("disposable PostgreSQL did not become ready")
    def fact(name, started, **data):
        facts.append({"scenario":name,"status":"PASS","elapsed_seconds":round(time.perf_counter()-started,3),**data})
        print(json.dumps(facts[-1]),flush=True)
    try:
        command(["docker","start",source],stdout=subprocess.DEVNULL); ready(source)
        dump=folder/"recovery-point-1.dump"
        with dump.open("xb") as out:command(["docker","exec",source,"pg_dump","-U",USER,"-d",USER,"-Fc","--no-owner"],stdout=out,stderr=subprocess.PIPE)
        digest=hashlib.sha256(dump.read_bytes()).hexdigest()
        command(["docker","stop",source],stdout=subprocess.DEVNULL)
        command(["docker","run","-d","--name",target,"--label","azums.test=rsg01-durability","--cpus","2","--memory","1024m","--pids-limit","256",
                 "--tmpfs","/rsg-pressure:rw,size=8m,mode=1777","-p",f"127.0.0.1:{port}:5432","-e","POSTGRES_USER="+USER,"-e","POSTGRES_DB="+USER,
                 "-e","POSTGRES_PASSWORD_FILE=/run/secrets/password","--mount",f"type=bind,source={folder/'password'},target=/run/secrets/password,readonly",image],stdout=subprocess.DEVNULL)
        ready(target)
        started=time.perf_counter()
        with dump.open("rb") as src:
            restored=subprocess.run(["docker","exec","-i",target,"pg_restore","-U",USER,"-d",USER,"--no-owner","--exit-on-error"],stdin=src,capture_output=True)
        (folder/"restore.log").write_bytes(restored.stderr)
        assert restored.returncode==0,"restore failed; inspect private "+str(folder/"restore.log")
        tables=sql("SELECT count(*) FROM pg_tables WHERE schemaname='public'")[0][0]
        fk=sql("SELECT count(*) FROM pg_constraint WHERE contype='f' AND NOT convalidated")[0][0]
        assert tables>=212 and fk==0
        financial_sql="""SELECT json_build_object('transfers',(SELECT json_agg(row_to_json(t) ORDER BY id) FROM native_transfers t),
          'deposits',(SELECT json_agg(row_to_json(t) ORDER BY id) FROM native_deposits t),
          'usage',(SELECT json_agg(row_to_json(t) ORDER BY id) FROM native_usage_events t),
          'outbox',(SELECT json_agg(row_to_json(t) ORDER BY id) FROM native_webhook_deliveries t),
          'cursors',(SELECT json_agg(row_to_json(t) ORDER BY receiving_id) FROM native_receiving_polling t),
          'audit',(SELECT json_agg(row_to_json(t) ORDER BY sequence) FROM iam_audit t))::text"""
        before=hashlib.sha256(sql(financial_sql)[0][0].encode()).hexdigest()
        fact("restore_point_1_and_validated_foreign_keys",started,tables=tables,invalid_foreign_keys=fk,backup_sha256=digest)
        sql("CREATE TABLE rsg01_durability_probe(id integer PRIMARY KEY, value text NOT NULL)")
        sql("INSERT INTO rsg01_durability_probe VALUES(1,'committed-before-crash')")
        started=time.perf_counter()
        pending=psycopg2.connect(host="127.0.0.1",port=port,user=USER,password=password,dbname=USER)
        cur=pending.cursor(); cur.execute("INSERT INTO rsg01_durability_probe VALUES(2,'must-roll-back')");cur.execute("SELECT pg_backend_pid()");pid=cur.fetchone()[0]
        sql("SELECT pg_terminate_backend(%s)",(pid,))
        try:pending.commit();raise AssertionError("terminated transaction committed")
        except psycopg2.Error:pass
        pending.close()
        assert sql("SELECT id FROM rsg01_durability_probe ORDER BY id")==[(1,)]
        fact("database_connection_termination_rolls_back_uncommitted_work",started)
        pending=psycopg2.connect(host="127.0.0.1",port=port,user=USER,password=password,dbname=USER)
        cur=pending.cursor();cur.execute("INSERT INTO rsg01_durability_probe VALUES(3,'uncommitted-during-postgres-kill')")
        started=time.perf_counter()
        command(["docker","kill","--signal","KILL",target],stdout=subprocess.DEVNULL)
        pending.close()
        command(["docker","start",target],stdout=subprocess.DEVNULL);ready(target)
        assert sql("SELECT id FROM rsg01_durability_probe ORDER BY id")==[(1,)]
        assert hashlib.sha256(sql(financial_sql)[0][0].encode()).hexdigest()==before
        fact("postgres_kill_restart_wal_recovery",started,committed_retained=True,uncommitted_rolled_back=True,financial_cursor_outbox_audit_fingerprint_preserved=True)
        started=time.perf_counter()
        dump2=folder/"recovery-point-2.dump"
        with dump2.open("xb") as out:command(["docker","exec",target,"pg_dump","-U",USER,"-d",USER,"-Fc","--no-owner"],stdout=out,stderr=subprocess.PIPE)
        digest2=hashlib.sha256(dump2.read_bytes()).hexdigest();assert digest2!=digest
        assert dump.is_file() and hashlib.sha256(dump.read_bytes()).hexdigest()==digest
        sql("CREATE DATABASE rsg01_recovery_point2")
        with dump2.open("rb") as src:command(["docker","exec","-i",target,"pg_restore","-U",USER,"-d","rsg01_recovery_point2","--exit-on-error","--no-owner"],stdin=src,capture_output=True)
        assert sql("SELECT id FROM rsg01_durability_probe ORDER BY id",database="rsg01_recovery_point2")==[(1,)]
        assert hashlib.sha256(sql(financial_sql,database="rsg01_recovery_point2")[0][0].encode()).hexdigest()==before
        # pg_restore parses an intentionally truncated archive in a separate
        # scratch database. The original two recovery points are never changed.
        truncated=folder/"intentionally-truncated.dump"
        truncated.write_bytes(dump2.read_bytes()[:max(10,dump2.stat().st_size//2)])
        assert hashlib.sha256(truncated.read_bytes()).hexdigest()!=digest2
        sql("CREATE DATABASE rsg01_corruption_probe")
        with truncated.open("rb") as src:r=subprocess.run(["docker","exec","-i",target,"pg_restore","-U",USER,"-d","rsg01_corruption_probe","--exit-on-error","--no-owner"],stdin=src,capture_output=True)
        assert r.returncode!=0,"truncated backup must not be certified"
        fact("two_retained_points_and_corrupted_backup_rejection",started,recovery_points=2,second_point_restored_and_verified=True,truncation_detected=True,retained_hashes=[digest,digest2])
        started=time.perf_counter()
        # The constrained tablespace is RAM-backed and capped at 8 MiB. Filling
        # it exercises real PostgreSQL ENOSPC without filling the host/PGDATA.
        command(["docker","exec","--user","0",target,"sh","-c","mkdir /rsg-pressure/tablespace && chown postgres:postgres /rsg-pressure/tablespace"],capture_output=True)
        sql("CREATE TABLESPACE rsg01_limited LOCATION '/rsg-pressure/tablespace'")
        sql("CREATE TABLE rsg01_disk_pressure(id integer, value text) TABLESPACE rsg01_limited")
        failed=False; code=None
        try:
            sql("INSERT INTO rsg01_disk_pressure SELECT g,string_agg(md5((g::bigint*100+j)::text),'') FROM generate_series(1,40000) g CROSS JOIN generate_series(1,16) j GROUP BY g")
        except psycopg2.Error as e:
            code=e.pgcode;failed=code in ("53100","53200","58030")
        assert failed,("storage fault not reached",code)
        assert sql("SELECT count(*) FROM rsg01_disk_pressure")[0][0]==0
        sql("INSERT INTO rsg01_durability_probe VALUES(4,'default-volume-remains-available')")
        assert hashlib.sha256(sql(financial_sql)[0][0].encode()).hexdigest()==before
        fact("bounded_postgres_tablespace_exhaustion",started,tmpfs_limit_bytes=8*1024*1024,sqlstate=code,failed_insert_rolled_back=True,financial_records_preserved=True,pgdata_disk_exhaustion_tested=False)
        result={"status":"PASS","scope":"LOCAL_POSTGRES_DURABILITY_FAULTS","qa_run":run,"resource_limits":{"cpu":2,"memory_mib":1024,"pressure_tmpfs_mib":8},"scenarios":facts,
                "real_provider_requests":0,"pushed":False,"vps_used":False,"production_disaster_recovery_certified":False,"pgdata_host_disk_exhaustion_tested":False}
        (folder/"validation.json").write_text(json.dumps(result,indent=2)+"\n")
        print(json.dumps({"status":"PASS","evidence":str(folder.relative_to(ROOT))}),flush=True)
        return folder
    finally:
        subprocess.run(["docker","stop",target],capture_output=True)
        subprocess.run(["docker","stop",source],capture_output=True)


if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("run");drill(p.parse_args().run)
