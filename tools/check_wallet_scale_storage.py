"""Run the retained PostgreSQL baseline, wallet scale, and quarantine repair locally."""
import hashlib
from pathlib import Path

BASE = Path(__file__).with_name('check_browser_wallet_provisioner_storage.py')
baseline = BASE.read_text(encoding='utf-8')
entry = "exec(compile(source,str(Path(__file__)),'exec'),{'__name__':'__main__','__file__':str(Path(__file__).resolve())})"
assert baseline.count(entry) == 1
namespace = {'__file__': str(BASE.resolve())}
exec(compile(baseline.replace(entry, ''), str(BASE), 'exec'), namespace)
source = namespace['source'].replace('len(migrations)==77', 'len(migrations)==79')
journal_seed = '        for path in migrations:sql("INSERT INTO _sqlx_migrations'
assert source.count(journal_seed) == 1
source = source.replace(journal_seed, journal_seed.replace('migrations:', 'migrations[:78]:'))
source = source.replace('browser-provisioner-storage-', 'wallet-scale-storage-')
marker = "        status='PASS_ISOLATED_BROWSER_PROVISIONER_SQL'"
assert source.count(marker) == 1
fixture = Path(__file__).with_name('wallet_scale_storage_cases.py')
from wallet_scale_storage_cases import CASES

source = source.replace(marker, CASES + "\n        status='PASS_ISOLATED_WALLET_SCALE_SQL'")
source = source.replace('PASS_ISOLATED_BROWSER_PROVISIONER_SQL', 'PASS_ISOLATED_WALLET_SCALE_SQL')
root = Path(__file__).resolve().parents[1]
inputs = {
    str(path): hashlib.sha256(path.read_bytes()).hexdigest()
    for path in (
        root / 'migrations/0078_wallet_scale.sql', root / 'migrations/0079_scaled_wallet_quarantine.sql',
        root / 'infra/rsg02/wallet-scale-grants.sql',
        root / 'infra/rsg02/staging-runtime-tables.sql', fixture.resolve(), Path(__file__).resolve(),
    )
}
source = source.replace("        record={'source_inputs_sha256':", (
    '        scale_inputs_sha256=' + repr(inputs) + '\n'
    '        if not all(hashlib.sha256(Path(p).read_bytes()).hexdigest()==sha for p,sha in scale_inputs_sha256.items()):status="FAIL_WALLET_SCALE_SOURCE_DRIFT"\n'
    "        record={'scale_inputs_sha256':scale_inputs_sha256,'source_inputs_sha256':"
))
exec(compile(source, str(Path(__file__)), 'exec'), {'__name__': '__main__', '__file__': str(Path(__file__).resolve())})
