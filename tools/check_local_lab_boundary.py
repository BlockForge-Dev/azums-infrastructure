"""Check the normal service feature graph and compile without the test transport."""
from pathlib import Path
import subprocess

ROOT=Path(__file__).resolve().parents[1]

def main():
    for package in ['azums-api','azums-worker']:
        tree=subprocess.run(['cargo','tree','-p',package,'--edges','normal,build,features','--locked','--offline'],cwd=ROOT,capture_output=True,text=True,check=True)
        assert 'local-lab' not in tree.stdout,'isolated provider transport leaked into normal service feature graph'
    subprocess.run(['cargo','check','-p','azums-api','-p','azums-worker','--locked','--offline'],cwd=ROOT,check=True)
    print('PASS: normal API/worker builds exclude the local provider feature and identity test harness')

if __name__=='__main__':main()
