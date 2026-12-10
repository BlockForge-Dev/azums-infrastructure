"""Source-bound schema76 grant composition; inert until explicitly called."""
from pathlib import Path
def combined(source):
    source=Path(source)
    base=(source/'infra/rsg02/staging-database-roles.grants.sql').read_text(encoding='utf-8')
    if '<>75' in base:
        assert base.count('<>75')==2
        base=base.replace('<>75','<>76').replace('all 75 migrations','all 76 migrations')
    assert base.count('<>76')==2 and base.count('BEGIN;')==1 and 'COMMIT;' not in base
    runtime=(source/'infra/rsg02/staging-runtime-tables.sql').read_text(encoding='utf-8')
    browser=(source/'infra/rsg02/browser-oneoff-grants.sql').read_text(encoding='utf-8')
    assert 'BEGIN;' not in runtime+browser and 'COMMIT;' not in runtime+browser
    assert 'REVOKE ALL ON public.native_browser_oneoff_scopes' in browser
    return base+'\n'+runtime+'\n'+browser+'\nCOMMIT;\n'
