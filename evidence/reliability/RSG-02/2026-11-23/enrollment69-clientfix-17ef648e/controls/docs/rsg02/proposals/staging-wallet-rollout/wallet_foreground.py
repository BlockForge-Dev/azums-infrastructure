"""Measure the exact controlled Chrome PID, without reading any UI/credential."""
import ctypes,datetime,json,pathlib
from ctypes import wintypes
ROOT=pathlib.Path(__file__).resolve().parents[4]
FOLDER=ROOT/'.local/rsg02/20261121T222247Z-5e023960/customer-enrollment-ca25da64'
def measure():
    state=json.loads((FOLDER/'public-state.json').read_text());pid=state.get('browser_pid')
    assert isinstance(pid,int) and pid>0,'Controlled browser PID unavailable'
    user=ctypes.WinDLL('user32',use_last_error=True)
    user.GetForegroundWindow.restype=wintypes.HWND
    user.GetWindowRect.argtypes=[wintypes.HWND,ctypes.POINTER(wintypes.RECT)]
    user.GetWindowRect.restype=wintypes.BOOL
    user.IsWindowVisible.argtypes=[wintypes.HWND]
    user.IsWindowVisible.restype=wintypes.BOOL
    user.GetWindowThreadProcessId.argtypes=[wintypes.HWND,ctypes.POINTER(wintypes.DWORD)]
    window=user.GetForegroundWindow();actual=wintypes.DWORD();user.GetWindowThreadProcessId(window,ctypes.byref(actual))
    rectangle=wintypes.RECT();user.GetWindowRect(window,ctypes.byref(rectangle))
    visible=bool(user.IsWindowVisible(window))
    proof={'observed_utc':datetime.datetime.now(datetime.timezone.utc).isoformat(),'controlled_browser_pid':pid,'foreground_matches_controlled_chrome':actual.value==pid and visible and rectangle.right-rectangle.left>=700 and rectangle.bottom-rectangle.top>=500,'reads_ui_or_credentials':False}
    (FOLDER/'foreground-proof.json').write_text(json.dumps(proof,indent=2)+'\n')
    print(json.dumps(proof));return proof
if __name__=='__main__':measure()
