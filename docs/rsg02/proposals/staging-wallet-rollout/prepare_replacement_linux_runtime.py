"""Bind the previous tested local Linux adapter to this checkpoint's helper."""
import difflib,json
import validate_replacement_local as gate

def main():
    original=gate.approved.BASE/'check-linux-authority.py'
    old=original.read_text();needle="ROOT/'tools/check_database_authority.py'"
    assert old.count(needle)==2
    new=old.replace(needle,"candidate/'checkpoint/tools/check_database_authority.py'")
    # Container startup is orchestration time, distinct from the one-second
    # HTTP deadline inside the probe. Catch it as an unavailable observation,
    # clean the named probe, and let the existing bounded readiness gate decide.
    line=next(line for line in new.splitlines() if "answer=original_run(['docker','run'" in line)
    call=line.strip().replace("'--rm',", "'--rm','--name',probe,'--label','azums.test=linux-http-probe',").replace('timeout=10)','timeout=30)')
    replacement="""  probe='azums-linux-http-'+uuid.uuid4().hex[:10]
  try:
   CALL
  except subprocess.TimeoutExpired:
   leftover=original_run(['docker','inspect',probe],capture_output=True,timeout=5)
   if leftover.returncode==0:
    item=json.loads(leftover.stdout)[0];assert item['Config']['Labels'].get('azums.test')=='linux-http-probe'
    if item['State']['Running']:original_run(['docker','stop','--time','2',probe],capture_output=True,timeout=8)
   raise OSError('bounded local Docker probe startup timeout; API readiness unverified') from None""".replace('CALL',call)
    new=new.replace(line,replacement)
    folder=gate.BASE/'linux-runtime-adapter-v2';folder.mkdir(exist_ok=False)
    (folder/'controller.py').write_text(new,encoding='utf-8',newline='\n')
    (folder/'adapter.diff').write_text(''.join(difflib.unified_diff(old.splitlines(True),new.splitlines(True),fromfile='prior-tested-linux-adapter',tofile='candidate-helper-bound-adapter')),encoding='utf-8')
    gate.approved.f.controller.save(folder/'binding.json',{'scope':'LOCAL_LINUX_ADAPTER_CHECKPOINT_INPUT_ONLY',
        'prior_adapter_sha256':gate.approved.f.sha(original),'candidate_adapter_sha256':gate.approved.f.sha(folder/'controller.py'),
        'change':'candidate helper; named, cleaned Docker probe; container startup cap 30s; actual HTTP deadline stays 1s',
        'provider_requests':0,'ssh_sessions':0,'deployed':False})
    compile(new,'candidate_local_linux_adapter','exec')
    print(json.dumps({'status':'PREPARED_LOCAL_ONLY','controller':str(folder/'controller.py')}))

if __name__=='__main__':main()
