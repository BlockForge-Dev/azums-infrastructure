"""Prepare inert source-bound controls. Does not launch a browser or operator."""
import hashlib,json,re
import release

ROOT,HERE=release.ROOT,release.HERE
OLD=ROOT/'docs/rsg02/proposals/unused-native-preparation'
SCOPE=json.loads((HERE/'scope.json').read_text());FIRST=SCOPE['preparations'][0]
SOURCE='943ecdab33bea97f62f9cdff167b0a93fda59e61bb40c94d88d6032a101bc646'
POLICY=hashlib.sha256((ROOT/'docs/rsg02/BOUNDED-WALLET-SETUP-POLICY.md').read_bytes()).hexdigest()

def put(name,text):
    if name.endswith('.py'):compile(text,name,'exec')
    (HERE/name).write_text(text,encoding='utf-8',newline='\n')

def bind(text):
    for before,after in [('f351454ff6321d386baecee28e7da0e9cfb2cdd9c55d37740e4d5bb1f5b50e3b',SOURCE),
      ('f175b77bb3556f7c0f0404111232c73ac5ac2a2a5bf3922a748705e2810ad8a0',POLICY),
      ('f304f991-ba19-400b-85e6-334f6a06808c',FIRST['window_id']),('2f9b4852-0156-4c24-b3a0-b773225341e8',FIRST['disposition_id'])]:text=text.replace(before,after)
    for before,after in [('native73','native74'),('NATIVE73','NATIVE74'),('schema73','schema74'),('SCHEMA73','SCHEMA74'),('preparation73','preparation74'),('api73','api74')]:text=text.replace(before,after)
    return text

def main():
    put('operator_command.py',bind((OLD/'operator_command.py').read_text(encoding='utf-8')))
    service=(OLD/'service_spec.py').read_text(encoding='utf-8')
    for name,value in [('SOURCE',SOURCE),('OLD_SOURCE','f351454ff6321d386baecee28e7da0e9cfb2cdd9c55d37740e4d5bb1f5b50e3b'),('OLD_IMAGE','sha256:0bc1c214e106021325430f492c457e66a41a61f1e0c72f9570be6bcd4579ec9e')]:
        service,n=re.subn(r'^'+name+r" = '[a-z0-9:]+'$",name+' = '+repr(value),service,flags=re.M);assert n==1
    put('service_spec.py',service)
    remote=bind((OLD/'remote.py').read_text(encoding='utf-8'))
    remote=remote.replace("POLICY = '"+POLICY+"'","POLICY = '"+POLICY+"'\nSETUP="+repr(SCOPE['session_id'])+'\nPLANS='+repr(SCOPE['preparations']))
    marker='    def __init__(self, config):\n'
    remote=remote.replace(marker,marker+'''        global W,D
        ordinal=config.get('preparation_ordinal')
        require(type(ordinal) is int and 1<=ordinal<=3,'one reviewed preparation ordinal required')
        require(config.get('setup_session_id')==SETUP,'exact setup session required')
        plan=PLANS[ordinal-1];W,D=plan['window_id'],plan['disposition_id']
        require(type(config.get('execution_expires_epoch')) is int and config['execution_expires_epoch']>int(time.time())+360,'finite approved execution required')
''')
    remote=remote.replace('self.end = time.monotonic()+1800',"self.end = time.monotonic()+min(1800,config['execution_expires_epoch']-time.time())")
    start,end=remote.index('    def preflight(self):'),remote.index('    def start_watchdog(self):')
    remote=remote[:start]+(HERE/'remote_preflight.inc').read_text(encoding='utf-8')+'\n'+remote[end:]
    start,end=remote.index('    def append_review(self, approval):'),remote.index('    def prepare(self):')
    remote=remote[:start]+(HERE/'session_methods.inc').read_text(encoding='utf-8')+'\n'+remote[end:]
    remote=remote.replace('expires_epoch=issued+900,',"expires_epoch=min(issued+900,self.setup_expiry or issued+1800,self.config['execution_expires_epoch']-60),")
    remote=remote.replace('signal.alarm(1800)','signal.alarm(max(1,int(session.end-time.monotonic())))')
    put('remote.py',remote)
    local=bind((OLD/'local.py').read_text(encoding='utf-8'))
    local=local.replace('import native_create_capsule as capsule','from capsule_binding import capsule')
    local=local.replace('from clock_alignment import align','from clock_binding import align')
    local=local.replace('import rollout','import rollout\nSCOPE=json.loads((pathlib.Path(__file__).parent/\'scope.json\').read_text())\nORDINAL=int(sys.argv[sys.argv.index(\'--preparation\')+1]) if \'--preparation\' in sys.argv else 1\nTRANSPORT_RUN=int(sys.argv[sys.argv.index(\'--transport-run\')+1]) if \'--transport-run\' in sys.argv else 1\nassert 1<=ORDINAL<=3 and 1<=TRANSPORT_RUN<=3\nPLAN=SCOPE[\'preparations\'][ORDINAL-1]')
    local=local.replace("W='"+FIRST['window_id']+"'","W=PLAN['window_id']")
    local=local.replace("CASE=BASE/('native-create-'+W)","CASE=BASE/('native-create-'+W+'-transport-'+str(TRANSPORT_RUN))\nassert capsule.BASE==BASE and pathlib.Path(capsule.__file__).resolve()==pathlib.Path(__file__).with_name('native_create_capsule.py').resolve()")
    local=local.replace("IMAGE_FOLDER=next(BASE.glob('linux-f351454ff632-*'))",'')
    local=local.replace("    from cryptography.hazmat.primitives.asymmetric import rsa",'''    if TRANSPORT_RUN>1:
        previous=BASE/('native-create-'+W+'-transport-'+str(TRANSPORT_RUN-1))
        result=read(previous/'session-result.json')
        assert type(result['exit_code']) is int,'Preserved prior transport result required'
        assert not any((previous/name).exists() for name in ['prepare-result.json','active-review.json','relay-once.json','creation-capsule.json']),'Only conclusively unarmed transport may resume'
        assert not list(previous.glob('*.command.json')) and not list(previous.glob('*.processing')),'No queued or uncertain operator action may be replayed'
    from cryptography.hazmat.primitives.asymmetric import rsa''')
    local=local.replace('unused-native-preparation-execution-decision.json','bounded-setup-execution-decision.json').replace('APPROVED_EXACT_UNUSED_NATIVE_PREPARATION_EXECUTION','APPROVED_EXACT_BOUNDED_WALLET_SETUP_EXECUTION')
    local=local.replace('    rollout.validate_decision(decision)',"    rollout.validate_decision(decision)\n    assert int(datetime.datetime.fromisoformat(decision['observed_utc']).timestamp())+3600>int(time.time())+360,'Approved execution expired; no authority issued'")
    local=local.replace("'disposition_id':'"+FIRST['disposition_id']+"'","'disposition_id':PLAN['disposition_id']")
    local=local.replace("    config['libraries']={}","    config.update(setup_session_id=SCOPE['session_id'],preparation_ordinal=ORDINAL,transport_run=TRANSPORT_RUN,unarmed_preflight_continuation=TRANSPORT_RUN>1,execution_expires_epoch=int(datetime.datetime.fromisoformat(decision['observed_utc']).timestamp())+3600)\n    config['libraries']={}")
    local=local.replace('    assert not (CASE/\'ssh-reserved.json\').exists()',"    assert not (CASE/'ssh-reserved.json').exists()\n    claimed=False\n    for slot in range(1,4):\n        try:\n            save(BASE/('native-ssh-slot-'+str(slot)+'.json'),{'window_id':W,'preparation_ordinal':ORDINAL,'transport_run':TRANSPORT_RUN,'reserved_before_connection':True})\n            claimed=True;break\n        except FileExistsError:pass\n    assert claimed,'Three-session native SSH budget exhausted; no new connection' ")
    local=local.replace('def serve():\n',"def serve():\n    decision=read(ROOT/'docs/rsg02/bounded-setup-execution-decision.json');rollout.validate_decision(decision)\n    checked=read(CASE/'cleanup-preflight.json')\n    assert checked['status']=='PASS_ACTUAL_PRIVATE_CASE_WATCHDOG_SUBPROCESS_AND_EXPIRY' and checked['capsule_source_sha256']==sha(pathlib.Path(capsule.__file__)) and checked['scope_base']==str(BASE),'Actual local cleanup process must pass before SSH'\n")
    local=local.replace('    end=time.monotonic()+1800',"    end=time.monotonic()+min(1800,config['execution_expires_epoch']-time.time())")
    reserve="                    send({'action':'submit','stdin_base64':base64.b64encode(stdin).decode()})"
    assert local.count(reserve)==1
    start=local.index('                def submit_once(window,stdin):\n')
    stop=local.index('                result=capsule.relay(',start)
    local=local[:start]+'''                def submit_once(window,stdin):
                    return reserve_then_submit(send,receive,record,window,stdin)
'''+local[stop:]
    callback='''def reserve_then_submit(send,receive,record,window,stdin):
    assert window==W and isinstance(stdin,bytes) and 0<len(stdin)<=65536,'Only the validated exact capsule may claim'
    send({'action':'reserve'})
    reserved=receive()
    assert reserved['action']=='reserve' and reserved['status']=='complete' and reserved['result'].get('reserved') is True,'Durable reservation required before submission'
    record(reserved)
    send({'action':'submit','stdin_base64':base64.b64encode(stdin).decode()})
    response=receive();assert response['action']=='submit' and response['status']=='complete';record(response)
    return response['result']


'''
    local=local.replace('def serve():\n',callback+'def serve():\n')
    local=local.replace("parser.add_argument('--continue-unarmed',action='store_true');","parser.add_argument('--continue-unarmed',action='store_true');parser.add_argument('--preparation',type=int,choices=[1,2,3],default=1);parser.add_argument('--transport-run',type=int,choices=[1,2,3],default=1);")
    put('local.py',local)
    workflow=bind((OLD/'workflow.py').read_text(encoding='utf-8'))
    workflow=workflow.replace("    return json.loads(path.read_text(encoding='utf-8-sig'))", "    from ipc_read import read_json\n    return read_json(path)")
    workflow=workflow.replace("    assert acceptance['status']=='PASS_LOCAL_COORDINATOR_BOUNDARY_TESTS_ONLY' and acceptance['tests_passed']==22\n    assert all(local.sha(pathlib.Path(__file__).parent/name)==digest for name,digest in acceptance['control_hashes'].items()), 'Coordinator changed after local acceptance'", "    from acceptance import validate\n    validate(acceptance)")
    workflow=workflow.replace("    assert all(local.sha(pathlib.Path(__file__).parent/name)==digest for name,digest in acceptance['control_hashes'].items()), 'Coordinator changed while waiting; keep creation unarmed'", "    validate(acceptance)")
    workflow=workflow.replace("SCRIPT=pathlib.Path(__file__).with_name('local.py')","SCRIPT=pathlib.Path(__file__).with_name('local.py')\nFLAGS=['--preparation',str(local.ORDINAL),'--transport-run',str(local.TRANSPORT_RUN)]")
    workflow=workflow.replace("str(SCRIPT),'", "str(SCRIPT),*FLAGS,'")
    workflow=workflow.replace("    operator('reserve');inbox(PROVIDER,'arm');","    inbox(PROVIDER,'arm');")
    workflow=workflow.replace('unused-native-preparation-execution-decision.json','bounded-setup-execution-decision.json')
    start,end=workflow.index('    folder=local.rollout.prior.BASE/\'customer-workflow\''),workflow.index('    end=time.monotonic()+900')
    workflow=workflow[:start]+'''    # Reuse a still-authenticated genuine customer browser, never copy cookies.
    prior=local.ROOT/'.local/rsg02/20261121T222247Z-5e023960/unused-native-preparation-local/customer-workflow'
    candidates=[prior,*sorted(local.BASE.glob('customer-workflow-[123]-[123]'))]
    live=[p for p in candidates if (p/'public-state.json').exists() and read(p/'public-state.json').get('phase')=='customer_wallet_open']
    if live:
        folder=live[0]
    else:
        folder=local.BASE/('customer-workflow-'+str(local.ORDINAL)+'-'+str(local.TRANSPORT_RUN))
        assert not folder.exists(),'Preserve earlier customer browser'
        source=(local.ROOT/'.local/rsg02/20261121T222247Z-5e023960/native-stamp-completion-local/native72-customer-2.cjs').read_text(encoding='utf-8')
        anchor="const folder=BASE+'/customer-connection-2';";assert source.count(anchor)==1
        target=folder.with_suffix('.cjs')
        source=source.replace('const lifetime=setTimeout(()=>context.close(),60*60*1000);','const lifetime=setTimeout(()=>context.close(),3*60*60*1000);')
        target.write_text(source.replace(anchor,'const folder='+__import__('json').dumps(str(folder).replace('\\\\','/'))+';'),encoding='utf-8')
        child(['node',str(target),'--open'],CASE/'customer-workflow.log')
        wait_file(folder/'public-state.json',90)
'''+workflow[end:]
    # A complete real local cleanup process must pass before any remote authority.
    workflow=workflow.replace("    progress('WAITING_FOR_REAL_DEVICE_READINESS')","    from check_cleanup_process import main as check_cleanup_process\n    checked=check_cleanup_process()\n    save_new(CASE/'cleanup-preflight.json',checked)\n    progress('WAITING_FOR_REAL_DEVICE_READINESS')")
    put('workflow.py',workflow)
    provider=(OLD/'provider.cjs').read_text(encoding='utf-8')
    start,end=provider.index('const CASE='),provider.index('\nconst folder=')
    case_code="const scope=JSON.parse(fs.readFileSync(__dirname+'/scope.json','utf8'));const ordinal=Number(process.argv.includes('--preparation')?process.argv[process.argv.indexOf('--preparation')+1]:1);const transport=Number(process.argv.includes('--transport-run')?process.argv[process.argv.indexOf('--transport-run')+1]:1);assert(Number.isInteger(ordinal)&&ordinal>=1&&ordinal<=3&&Number.isInteger(transport)&&transport>=1&&transport<=3);const CASE=ROOT+'/.local/rsg02/20261121T222247Z-5e023960/setup-session-local/native-create-'+scope.preparations[ordinal-1].window_id+'-transport-'+transport;"
    provider=provider[:start]+case_code+provider[end:]
    put('provider.cjs',provider)
    print(json.dumps({'status':'LOCAL_INERT_SETUP_CONTROLS_PREPARED','source_sha256':SOURCE,'policy_sha256':POLICY,'provider_queries':0,'rollout_authorized':False}))

if __name__=='__main__':main()
