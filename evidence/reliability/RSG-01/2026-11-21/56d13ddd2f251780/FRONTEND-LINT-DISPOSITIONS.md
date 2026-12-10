# Frontend lint dispositions

The previous sealed gate reported 20 warnings, zero errors. Nineteen concerned
Fast Refresh module exports; one concerned the session effect's missing refresh
dependency. No lint rule has been disabled or downgraded.

| Owner / module | Previous warnings | Classification and disposition |
| --- | ---: | --- |
| connected/session.tsx effect | 1 | Application lifecycle and identity correctness. Fixed with a stable callback and explicit effect dependencies. Monotonic invalidation prevents a stale response matching a later refresh epoch after StrictMode cleanup. A regression actually failed before the fix by rendering the obsolete identity, then passed after the fix. |
| connected/session.tsx useSession export | 1 | Intentionally retained Fast Refresh export warning. Context hook and provider share a module; this affects development HMR boundaries, not authorization or deployed lifecycle. |
| connected/mfa-secrets.tsx helpers | 2 | Intentionally retained Fast Refresh export warnings for helpers used by the secret controls. Actual visibility/copy/download behavior remains covered by frontend tests. |
| internal/lovable/catalog.tsx | 4 | Intentionally retained Fast Refresh warnings for exported catalog/configuration values alongside visual components. |
| internal/lovable/data.tsx | 7 | Intentionally retained Fast Refresh warnings for exported data access/hooks alongside components. This classification does not permit fixture financial data in the application. |
| internal/lovable/kit.tsx | 3 | Intentionally retained Fast Refresh warnings for shared UI helpers alongside components. |
| internal/lovable/sections.tsx | 1 | Intentionally retained Fast Refresh warning for a shared export alongside sections. |
| ui/button.tsx | 1 | Intentionally retained Fast Refresh warning for the shared button variants export. |

Expected final result: zero errors, zero exhaustive-deps warnings, 19 development
Fast Refresh warnings. The final lint log is authoritative. Retention avoids an
unnecessary rewrite of the supplied Lovable component structure. A full page
reload during development is acceptable; financial or authentication correctness
warnings are not. Final tests and builds must execute on the frozen source.

Retained regression logs (private; SHA-256 binds exact contents):

- `.local\rsg01-closure\0522f8287096\session-before.log`: `836c3ff073f0211e5838f9f2be974861a1f218ea1218270f7928e73df947d6fa`.
- `.local\rsg01-closure\0522f8287096\session-after.log`: `fc0692a0e99834b698171e02da0ea4fd522766e5d6cc09e42176ba4f3f3da413`.

## Compact test report source binding

Vitest compact output records totals rather than file names. A separate discovery check compared all 34 discovered files with the frozen source manifest and the 34-file/165-test passing result. Its explicitly labelled inventory was appended to the unsealed current stage log; the original bytes and digest are retained. This is metadata verification, not invented or additional test execution.

Inventory evidence: `.local\rsg01\final-557f3ef64005\frontend-test-inventory.json`; SHA-256 `5c64e716c646f6e477897dc2c59034a4ae87e3a5f37bc8f678dd700895495ab5`.

Before publishing a reproduction with compact Vitest output, save and run the following helper from the repository root with the completed gate directory as its argument. It performs the same source binding without changing application source.

```python
"""Bind compact passing counts to real discovered files; does not rerun tests."""
import hashlib,json,re,subprocess,sys
from pathlib import Path
root=Path.cwd();gate=root/sys.argv[1]
sys.path.insert(0,str(root/'tools'))
from rsg01_baseline import sources
manifest=json.loads((gate/'source-hashes.json').read_text(encoding='utf-8'))
assert sources()==manifest
log=gate/'frontend_tests.log';original=log.read_bytes()
text=original.decode('utf-8');assert 'SUPPLEMENTARY_DISCOVERY_INVENTORY' not in text
files=int(re.findall(r'Test Files\s+(\d+) passed',text)[-1])
tests=int(re.findall(r'Tests\s+(\d+) passed',text)[-1])
command=['node','node_modules/vitest/vitest.mjs','list','--filesOnly']
run=subprocess.run(command,cwd=root/'apps/web',capture_output=True,text=True,encoding='utf-8',check=True)
listed={line.strip().replace('\\','/') for line in run.stdout.splitlines() if line.strip()}
expected={p.removeprefix('apps/web/') for p in manifest if p.startswith('apps/web/src/') and ('.test.' in p or '.spec.' in p) and p.endswith(('.ts','.tsx'))}
assert listed==expected and len(listed)==files
assert 'src/components/connected/session-lifecycle.test.tsx' in listed
assert sources()==manifest
result={'status':'PASS_FILE_INVENTORY_VERIFICATION','scope':'discovery_and_source_binding_not_additional_test_execution','command':command,'cwd':'apps/web','passing_test_files_from_original_run':files,'passing_tests_from_original_run':tests,'original_compact_log_sha256':hashlib.sha256(original).hexdigest(),'source_unchanged':True,'files':{p:manifest['apps/web/'+p] for p in sorted(listed)}}
evidence=gate/'frontend-test-inventory.json';evidence.write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8')
with log.open('ab') as out:out.write(b'\nSUPPLEMENTARY_DISCOVERY_INVENTORY (not another test execution)\n'+json.dumps(result,indent=2).encode()+b'\n')
print(json.dumps(result,indent=2))
```
