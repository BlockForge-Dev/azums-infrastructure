"""Package only SDK source, declarations and runtime; never local credentials or node_modules."""
from pathlib import Path
import zipfile,hashlib
R=Path(__file__).resolve().parents[1];root=R/'sdk/typescript';out=R/'sdk/typescript/azums-sdk.zip'
paths=sorted([*root.glob('src/*.ts'),*root.glob('dist/*.js'),*root.glob('dist/*.d.ts'),root/'package.json',root/'tsconfig.json',root/'README.md',root/'package-lock.json'])
paths=[p for p in paths if 'typecheck_examples' not in p.name]
assert all(p.is_file() for p in paths) and (root/'dist/index.js') in paths
with zipfile.ZipFile(out,'w',compression=zipfile.ZIP_DEFLATED,compresslevel=9) as z:
 for p in paths:
  i=zipfile.ZipInfo('azums-sdk/'+p.relative_to(root).as_posix(),date_time=(2026,11,17,0,0,0));i.create_system=0;i.compress_type=zipfile.ZIP_DEFLATED;i.external_attr=0o100644<<16;z.writestr(i,p.read_bytes().replace(b'\r\n',b'\n'))
print('Packaged',len(paths),'local SDK files; SHA256',hashlib.sha256(out.read_bytes()).hexdigest())
