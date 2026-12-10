"""Patch only the isolated frontend copy; accepted root source stays frozen."""
import hashlib,pathlib
ROOT=pathlib.Path(__file__).resolve().parents[4]
WEB=ROOT/'.local/rsg02/20261121T222247Z-5e023960/frontend-wallet-continuation/web'
def main():
    target=WEB/'src/components/connected/native-wallets.tsx'
    original=ROOT/'apps/web/src/components/connected/native-wallets.tsx'
    assert target.read_bytes()==original.read_bytes(),'Isolated patch already applied or source changed'
    value=target.read_text(encoding='utf-8')
    needle='  function begin(originalReference = reference) {'
    addition='''  function startApprovedSetup() {
    void action(async () => {
      const latest = await capabilities.refetch();
      if (latest.error || latest.data?.manual_enrollment_available !== true) {
        throw new Error("Wallet setup is unavailable. Please refresh.");
      }
      // Change the current view only. Retain original idempotency keys and
      // device fences so an old result can never become a fresh retry.
      sessionStorage.removeItem(storage);
      setEnrollmentId(undefined);
      setReference("");
      setSavedCredential(false);
    });
  }
'''
    assert value.count(needle)==1;value=value.replace(needle,addition+needle)
    needle='pending.data.enrollments.length === 0 && ('
    replacement='''(pending.data.enrollments.length === 0 ||
                  (capabilities.data?.manual_enrollment_available === true &&
                    !capabilities.isError)) && ('''
    assert value.count(needle)==1;value=value.replace(needle,replacement)
    needle='''                  {enrollment.data.state === "awaiting_credential" &&'''
    addition='''                  {enrollment.data.state === "awaiting_manual_approval" &&
                    !enrollment.data.unexpired &&
                    capabilities.data?.manual_enrollment_available === true &&
                    !capabilities.isError && (
                      <Button disabled={busy} onClick={startApprovedSetup}>
                        Start approved wallet setup
                      </Button>
                    )}
'''
    assert value.count(needle)==1;value=value.replace(needle,addition+needle)
    target.write_text(value,encoding='utf-8',newline='\n')
    source=pathlib.Path(__file__).with_name('native-wallet-continuation.test.tsx')
    (WEB/'src/components/connected/native-wallet-continuation.test.tsx').write_bytes(source.read_bytes())
    assert original.read_bytes()!=target.read_bytes()
    print({'isolated_ui_sha256':hashlib.sha256(target.read_bytes()).hexdigest(),'accepted_root_ui_modified':False})
if __name__=='__main__':main()
