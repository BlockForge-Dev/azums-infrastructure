"""Bounded headless review of local built public pages; no publication."""
from pathlib import Path
import json,os,socket,subprocess,time,sys,re
from urllib.request import urlopen
ROOT=Path(__file__).resolve().parents[4];W=ROOT/'.local/strategy/2026-11-22-correctness';OUT=W/'strategy-evidence/public-ui'
def main():
    global OUT
    if len(sys.argv)>1:
        assert re.fullmatch('[a-z0-9-]+',sys.argv[1]);OUT=OUT.with_name('public-ui-'+sys.argv[1])
    assert not OUT.exists();OUT.mkdir()
    with socket.socket() as s:s.bind(('127.0.0.1',0));port=s.getsockname()[1]
    allowed={'SYSTEMROOT','WINDIR','TEMP','TMP','COMSPEC','PATHEXT','PATH','LOCALAPPDATA','APPDATA','USERPROFILE','PROGRAMFILES','PROGRAMFILES(X86)'}
    env={k:v for k,v in os.environ.items() if k.upper() in allowed};env.update(HOST='127.0.0.1',PORT=str(port),NITRO_HOST='127.0.0.1',NITRO_PORT=str(port),NODE_ENV='production')
    with (OUT/'server.log').open('wb') as log:
        server=subprocess.Popen(['node','.output/server/index.mjs'],cwd=W/'apps/web',env=env,stdout=log,stderr=log,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
        try:
            origin=f'http://127.0.0.1:{port}'
            for _ in range(60):
                if server.poll() is not None:raise RuntimeError('Local preview exited')
                try:
                    with urlopen(origin+'/site',timeout=1) as response:
                        if response.status==200:break
                except OSError:time.sleep(.25)
            else:raise RuntimeError('Local preview readiness deadline')
            with (OUT/'browser.log').open('wb') as out:
                p=subprocess.run(['node',str(Path(__file__).with_name('screens.cjs')),origin,str(OUT)],cwd=ROOT,env=env,stdout=out,stderr=out,timeout=150)
            assert p.returncode==0,'Local screenshot check failed; preserve evidence'
            print((OUT/'validation.json').read_text(),flush=True)
        finally:
            if server.poll() is None:server.terminate();server.wait(timeout=10)
if __name__=='__main__':main()
