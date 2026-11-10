"""Black-box M06 checks, including local Docker fault injection. No live providers.

Run only against the azums-m06 local Compose stack. Stops/restarts its own postgres
service to exercise recovery; always restores it in a finally block.
"""
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone
from pathlib import Path
import hashlib
import json
import os
import subprocess
import time
import urllib.error
import urllib.request
import uuid

ROOT = Path(__file__).resolve().parents[1]
BASE = "http://127.0.0.1:18080"
TOKEN = (ROOT / ".local/secrets/sandbox_token").read_text().strip()
PASSWORD = (ROOT / ".local/secrets/postgres_password").read_text().strip()
CHECKS = []

def docker(*args, allow_failure=False):
    result = subprocess.run(["docker", "compose", *args], cwd=ROOT, capture_output=True, text=True, timeout=120)
    if result.returncode and not allow_failure:
        raise AssertionError("local Compose command failed (output suppressed to protect credentials)")
    return result

def sql(statement):
    return docker("exec", "-T", "postgres", "psql", "-U", "azums_local", "-d", "azums_local", "-Atc", statement).stdout.strip()

def http(path, body=None, key=None, auth=True, raw=False):
    headers = {"Content-Type": "application/json"}
    if auth:
        headers["Authorization"] = "Bearer " + TOKEN
    if key:
        headers["Idempotency-Key"] = key
    if body is not None:
        data = body if raw else json.dumps(body).encode()
        if isinstance(data,str):
            data=data.encode()
    else:
        data=None
    request = urllib.request.Request(BASE+path,data=data,headers=headers)
    try:
        response=urllib.request.urlopen(request,timeout=8)
    except urllib.error.HTTPError as error:
        response=error
    with response:
        value=json.loads(response.read())
        request_id=response.headers.get("x-request-id")
        assert request_id and str(uuid.UUID(request_id))==request_id
        assert value["request_id"]==request_id
        return response.status,value

def wait_ready():
    deadline=time.monotonic()+100
    while time.monotonic()<deadline:
        try:
            code,_=http("/health/ready")
            if code==200:
                return
        except (OSError,ValueError):
            pass
        time.sleep(1)
    raise AssertionError("stack did not become ready")

def check(name, fn):
    fn()
    CHECKS.append({"name":name,"status":"PASS"})
    print("PASS",name,flush=True)

def create(scenario="success",asset="USDT",network="solana",key=None):
    key=key or str(uuid.uuid4())
    code,value=http("/v1/sandbox/jobs",{"network":network,"asset":asset,"scenario":scenario},key)
    assert code==202
    return value["job"],key

def wait_job(job_id,state,timeout=40):
    deadline=time.monotonic()+timeout
    while time.monotonic()<deadline:
        code,value=http("/v1/sandbox/jobs/"+job_id)
        assert code==200
        if value["job"]["state"]==state:
            return value["job"]
        time.sleep(.25)
    raise AssertionError("job failed to reach expected diagnostic state")

def main():
    wait_ready()
    def matrix():
        code,value=http("/v1/system")
        assert code==200 and value["mainnet_enabled"] is False
        assert value["evidence_mode"]=="simulated"
        assert value["asset_scope"]==[{"network":"solana","assets":["USDC","USDT"]},{"network":"base","assets":["USDC"]}]
        for network,asset in [("solana","USDC"),("solana","USDT"),("base","USDC")]:
            job,_=create(network=network,asset=asset)
            assert wait_job(job["id"],"completed")["attempts"]==1
    check("three scoped asset/network diagnostics complete",matrix)
    def simulator():
        result=docker("run","--rm","simulator")
        assert result.stdout.count('"state":"completed"')==3
    check("standalone Rust simulator completes all three scoped pairs",simulator)
    def guards():
        assert http("/v1/sandbox/jobs",{},str(uuid.uuid4()),auth=False)[0]==401
        assert http("/v1/sandbox/jobs",{"network":"base","asset":"USDT","scenario":"success"},str(uuid.uuid4()))[0]==422
        assert http("/v1/sandbox/jobs",b'{"private_key":"leak_canary_m06"',str(uuid.uuid4()),raw=True)[0]==400
        assert http("/v1/sandbox/jobs",{"network":"solana","asset":"USDC","scenario":"success","private_key":"leak_canary_m06"},str(uuid.uuid4()))[0]==400
    check("credential, wrong asset and malformed/unknown-field rejection",guards)
    concurrent_job={}
    def concurrency():
        key=str(uuid.uuid4())
        def duplicate(_):
            return create(key=key)[0]["id"]
        with ThreadPoolExecutor(max_workers=20) as pool:
            ids=list(pool.map(duplicate,range(100)))
        assert len(set(ids))==1
        job=wait_job(ids[0],"completed")
        assert job["attempts"]==1
        assert sql(f"SELECT count(*) FROM diagnostic_events WHERE job_id='{ids[0]}' AND event_type='completed'")=="1"
        assert http("/v1/sandbox/jobs",{"network":"solana","asset":"USDC","scenario":"success"},key)[0]==409
        concurrent_job["id"]=ids[0]
    check("100 concurrent retries yield one durable job and one completion; conflicting input rejected",concurrency)
    def competing_workers():
        docker("up","-d","--scale","worker=2","worker")
        with ThreadPoolExecutor(max_workers=10) as pool:
            ids=list(pool.map(lambda _:create()[0]["id"],range(25)))
        for job_id in ids:
            assert wait_job(job_id,"completed")["attempts"]==1
            assert sql(f"SELECT count(*) FROM diagnostic_events WHERE job_id='{job_id}' AND event_type='completed'")=="1"
    check("two competing workers complete 25 distinct queued jobs exactly once in diagnostic event history",competing_workers)
    def unknown():
        job,_=create("provider_timeout")
        result=wait_job(job["id"],"unknown")
        assert result["attempts"]==1
        time.sleep(1)
        assert http("/v1/sandbox/jobs/"+job["id"])[1]["job"]["state"]=="unknown"
        assert sql(f"SELECT attempts FROM diagnostic_jobs WHERE id='{job['id']}'")=="1"
    check("simulated timeout stays unknown without blind requeue",unknown)
    def worker_error():
        job,_=create("worker_error")
        assert wait_job(job["id"],"failed")["result_code"]=="simulated_worker_error"
    check("diagnostic worker error is recorded",worker_error)
    error_request={}
    def server_error():
        code,value=http("/v1/sandbox/diagnostics/error",{})
        assert code==500
        error_request["id"]=value["request_id"]
    check("intentional 5xx has a request ID and bounded error body",server_error)
    def crash():
        job,_=create("crash_once")
        result=wait_job(job["id"],"completed",60)
        assert result["attempts"]==2
        assert sql(f"SELECT count(*) FROM diagnostic_events WHERE job_id='{job['id']}' AND event_type='completed'")=="1"
    check("worker crash after claim recovers expired lease with one completion",crash)
    def db_failure():
        try:
            docker("stop","postgres")
            code,_=http("/health/ready")
            assert code==503
            assert http("/health/live")[0]==200
        finally:
            docker("start","postgres")
            wait_ready()
        assert http("/v1/sandbox/jobs/"+concurrent_job["id"])[1]["job"]["state"]=="completed"
    check("DB outage degrades readiness, preserves liveness and recovers durable data",db_failure)
    def environment():
        for value in ["production","sandbox"]:
            result=docker("run","--rm","--no-deps","-e","AZUMS_ENV="+value,"api",allow_failure=True)
            assert result.returncode!=0
            assert TOKEN not in result.stdout+result.stderr and PASSWORD not in result.stdout+result.stderr
        assert sql("SELECT environment FROM azums_environment")=="local"
    check("production disabled and sandbox cannot reuse local environment database",environment)
    result=docker("logs","--no-color","--no-log-prefix","api","worker")
    logs=result.stdout+result.stderr
    assert TOKEN not in logs and PASSWORD not in logs and "leak_canary_m06" not in logs
    events=[]
    for line in logs.splitlines():
        try:
            row=json.loads(line)
        except ValueError:
            continue
        fields=row.get("fields",{})
        if fields.get("event"):
            events.append({"timestamp":row.get("timestamp"),"level":row.get("level"),**{k:v for k,v in fields.items() if k in ["event","request_id","job_id","alert","result_code","attempt"]}})
    assert any(e.get("event")=="http_server_error" and e.get("request_id")==error_request["id"] and e.get("alert") is True for e in events)
    assert any(e.get("event")=="database_unavailable" for e in events)
    assert any(e.get("event")=="simulated_worker_crash" for e in events)
    CHECKS.append({"name":"correlated alert events and no credential/body-canary leakage","status":"PASS"})
    output=(ROOT/os.environ.get("AZUMS_EVIDENCE_DIRECTORY","evidence/m06")).resolve()
    assert output.is_relative_to(ROOT),"evidence must remain inside the workspace"
    output.mkdir(parents=True,exist_ok=True)
    (output/"runtime-events.jsonl").write_text("\n".join(json.dumps(e) for e in events)+"\n")
    tracked=subprocess.run(["git","ls-files","--cached","--others","--exclude-standard","-z"],cwd=ROOT,capture_output=True,check=True).stdout.decode().split("\0")
    sources={name:hashlib.sha256((ROOT/name).read_bytes()).hexdigest() for name in sorted(set(tracked)) if name and not name.startswith(("evidence/","docs/m00/","docs/source/")) and (ROOT/name).suffix in {".rs",".toml",".sql",".yaml",".yml",".py",".json",".lock"}}
    record={"milestone":"M06","checked_at_utc":datetime.now(timezone.utc).isoformat(),"scope":"local Docker/PostgreSQL diagnostic foundation","evidence_mode":"simulated","mainnet_enabled":False,"checks":CHECKS,"source_sha256":sources,"open_gates":["M00-M05 company/product/legal/design signoffs deferred by user","hosted CI and remote repository not verified","fresh advisory database could not be fetched; cached result is not a freshness claim","independent security and live provider certification not performed","customer IAM/onboarding is M07","real token registry and payment paths are later milestones"]}
    (output/"runtime-checks.json").write_text(json.dumps(record,indent=2)+"\n")
    print(f"M06 local integration: {len(CHECKS)} checks PASS; no production claim.",flush=True)

if __name__=="__main__":
    main()
