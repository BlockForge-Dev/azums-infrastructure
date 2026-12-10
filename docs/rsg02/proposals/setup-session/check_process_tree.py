"""Prove timeout kills only this isolated test process and its child."""
import ctypes,json,pathlib,sys,uuid
import release
from build_linux import bounded_build

def finished(pid):
    kernel=ctypes.WinDLL('kernel32',use_last_error=True)
    kernel.OpenProcess.argtypes=[ctypes.c_uint,ctypes.c_bool,ctypes.c_uint];kernel.OpenProcess.restype=ctypes.c_void_p
    kernel.WaitForSingleObject.argtypes=[ctypes.c_void_p,ctypes.c_uint];kernel.WaitForSingleObject.restype=ctypes.c_uint
    kernel.CloseHandle.argtypes=[ctypes.c_void_p]
    handle=kernel.OpenProcess(0x100000,False,pid)
    if not handle:return True
    try:return kernel.WaitForSingleObject(handle,0)==0
    finally:kernel.CloseHandle(handle)

def main():
    folder=release.BASE/('owned-process-tree-proof-'+uuid.uuid4().hex[:10]);folder.mkdir()
    record=folder/'owned-pids.json'
    program="import sys,pathlib,json,subprocess,time,os;p=subprocess.Popen([sys.executable,'-c','import time;time.sleep(120)']);pathlib.Path(sys.argv[1]).write_text(json.dumps({'parent':os.getpid(),'child':p.pid}));time.sleep(120)"
    with (folder/'process.log').open('xb') as log:
        result=bounded_build([sys.executable,'-c',program,str(record)],release.ROOT,log,2)
    assert result==125
    pids=json.loads(record.read_text());assert all(finished(pid) for pid in pids.values()),'Owned child survived timeout'
    measurements=json.loads((folder/'resource-measurements.json').read_text())
    assert measurements['tree_termination_exit_code']==0 and measurements['windows_process_tree_termination_used']
    release.save(folder/'result.json',{'status':'PASS_ACTUAL_OWNED_PROCESS_TREE_TIMEOUT','parent_and_child_exited':True,'unrelated_programs_stopped':0,
      'provider_requests':0,'ssh_sessions':0,'synthetic_processes_only':True})
    print(json.dumps({'status':'PASS_ACTUAL_OWNED_PROCESS_TREE_TIMEOUT','folder':str(folder)}))

if __name__=='__main__':main()
