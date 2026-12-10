"""Bounded encrypted export transport; diagnostics contain no raw SSH output."""
import hashlib,json,subprocess,threading,time
import backup_adapter as adapter
backup=adapter.backup

def classify(raw):
    value=raw.decode(errors='replace').lower()
    return next((label for needle,label in [('connection timed out','CONNECT_TIMEOUT'),('connection refused','CONNECT_REFUSED'),('permission denied','SSH_AUTH_REJECTED'),('host key verification failed','HOST_KEY_REJECTED'),('no route to host','NO_ROUTE')] if needle in value),'UNCLASSIFIED_TRANSPORT_FAILURE')

class ExportFailure(RuntimeError):
    def __init__(self,facts):
        super().__init__('Export failed; no automatic retry. '+facts['classification']);self.facts=facts

def export(command,script,archive,key,seconds=180,limit=backup.MAX_BYTES):
    started=time.monotonic();stderr_hash=hashlib.sha256();diagnostic=bytearray();writer_errors=[];events=[]
    process=subprocess.Popen(command,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
    def writer():
        try:process.stdin.write(script);process.stdin.close()
        except (BrokenPipeError,OSError) as error:writer_errors.append(type(error).__name__)
    def reader():
        for part in iter(lambda:process.stderr.read(65536),b''):
            stderr_hash.update(part)
            diagnostic.extend(part[:max(0,65536-len(diagnostic))])
    writers=threading.Thread(target=writer,daemon=True);readers=threading.Thread(target=reader,daemon=True)
    timer=threading.Timer(seconds,process.kill);timer.start();writers.start();readers.start();actual=None;error=None
    try:
        with archive.open('xb') as sink:actual=backup.encrypt(process.stdout,sink,key,limit=limit)
        process.wait(timeout=max(.01,seconds-(time.monotonic()-started)))
    except BaseException as caught:
        error=type(caught).__name__
    finally:
        if process.poll() is None:process.kill();process.wait(timeout=5)
        timer.cancel();writers.join(timeout=5);readers.join(timeout=5)
        for stream in [process.stdin,process.stdout,process.stderr]:
            try:stream.close()
            except (BrokenPipeError,OSError):pass
    for line in bytes(diagnostic).splitlines():
        try:
            value=json.loads(line)
            if value.get('stage')=='maintenance_started' and value.get('provider_requests')==0:
                event={'stage':'maintenance_started','provider_requests':0}
                if isinstance(value.get('started_utc'),str):event['started_utc']=value['started_utc']
                events.append(event)
            elif value.get('stage') in ('quiesced_for_single_export',) and value.get('provider_requests')==0:
                events.append({'stage':value['stage'],'provider_requests':0})
        except (ValueError,TypeError,KeyError):pass
    facts={'exit_code':process.returncode,'classification':'SUCCESS' if process.returncode==0 and not error and not writer_errors and actual and actual['plaintext_bytes']>5 else classify(bytes(diagnostic)),'stderr_sha256':stderr_hash.hexdigest(),'writer_errors':writer_errors,'failure_type':error,'elapsed_seconds':round(time.monotonic()-started,3),'export':actual,'events':events,'provider_requests':0,'automatic_retry':False}
    if facts['classification']!='SUCCESS':raise ExportFailure(facts)
    return facts
