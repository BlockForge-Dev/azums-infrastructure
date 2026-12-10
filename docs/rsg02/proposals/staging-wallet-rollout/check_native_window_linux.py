"""Export the local artifact and test its actual isolated Linux startup/roles.

Uses the previously checked warm HTTP probe without changing the application's
20-second startup or one-second HTTP deadlines. No hosted service is used.
"""
import argparse
import hashlib
import json
import difflib
import re
import subprocess
import sys
import uuid
from pathlib import Path
import native_window_release as release
from finalization_linux_runtime import adapter


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def save(path, value):
    with path.open('x', encoding='utf-8') as output:
        json.dump(value, output, indent=2)


def main(folder):
    folder = folder.resolve()
    assert folder.is_relative_to(release.BASE)
    manifest = release.manifest()
    fingerprint = release.approved.f.fingerprint(manifest)
    built = json.loads((folder/'result.json').read_text())
    assert built['status'] == 'BUILT_PENDING_RUNTIME_REVIEW' and built['source_sha256'] == fingerprint and built['source_unchanged']
    if not (folder/'release-image.json').exists():
        export_source = (Path(__file__).with_name('export_replacement_linux.py')).read_text()
        needle = 'import validate_replacement_local as gate'
        assert export_source.count(needle) == 1
        export_source = export_source.replace(needle, 'import native_window_release as gate')
        namespace = {'__name__': 'local_native_image_export'}
        exec(compile(export_source, 'local_native_image_export', 'exec'), namespace)
        namespace['main'](folder)
    assert release.manifest() == manifest
    exported = json.loads((folder/'release-image.json').read_text())
    assert exported['source_sha256'] == fingerprint and exported['image_id'] == built['image_id']
    assert sha(release.ROOT/exported['archive']) == exported['archive_sha256']
    before, source = adapter()
    # This adapter takes the checkpoint helper and candidate path as inputs;
    # it does not use or modify the old schema71 application's source/image.
    run = folder/('runtime72-'+uuid.uuid4().hex[:10])
    run.mkdir()
    original_harness = folder/'checkpoint/tools/check_database_authority.py'
    harness = original_harness.read_text(encoding='utf-8')
    assert 'len(migrations)==71' in harness and "b'71'" in harness and 'version=71' in harness
    bound_harness = re.sub(r'\b71\b', '72', harness).replace('explicit_restricted_migrator_45_to_68', 'explicit_restricted_migrator_45_to_72')
    marker = '        # Verify the ordinary executable actually serves using this principal.\n'
    assert bound_harness.count(marker) == 1
    bound_harness = bound_harness.replace(marker, '''        sql('GRANT UPDATE(dispatch_attempts) ON public.turnkey_native_device_windows TO azums_staging_runtime;')
        cli('startup_rejects_native_dispatch_column_leak','azums_staging_runtime',success=False)
        sql('REVOKE UPDATE(dispatch_attempts) ON public.turnkey_native_device_windows FROM azums_staging_runtime;')
'''+marker)
    bound_path = run/'schema72-authority-probe.py'
    bound_path.write_text(bound_harness, encoding='utf-8', newline='\n')
    (run/'authority-probe.diff').write_text(''.join(difflib.unified_diff(harness.splitlines(True), bound_harness.splitlines(True), fromfile='checkpoint-schema71-probe', tofile='bound-schema72-probe')), encoding='utf-8')
    original_expression = "candidate/'checkpoint/tools/check_database_authority.py'"
    assert source.count(original_expression) == 2
    source = source.replace(original_expression, 'pathlib.Path('+repr(str(bound_path))+')')
    source = source.replace("'same_checked_harness_sha256':", "'version_bound_harness_sha256':")
    compile(source, 'native72-warm-runtime-adapter', 'exec')
    script = run/'controller.py'
    script.write_text(source, encoding='utf-8', newline='\n')
    save(run/'adapter-binding.json', {'prior_adapter_sha256': hashlib.sha256(before.encode()).hexdigest(),
                                    'warm_adapter_sha256': sha(script), 'candidate_source_sha256': fingerprint,
                                    'checkpoint_harness_sha256': sha(original_harness), 'schema72_harness_sha256': sha(bound_path),
                                    'harness_binding': 'terminal version 71 to 72; add native dispatch-column privilege rejection; preserve existing checks and deadlines',
                                    'application_startup_deadline_seconds': 20, 'actual_http_deadline_ms': 1000,
                                    'provider_queries': 0, 'ssh_sessions': 0})
    with (run/'runtime.log').open('wb') as log:
        result = subprocess.run([sys.executable, str(script), str(folder)], cwd=release.ROOT, stdout=log, stderr=log, timeout=1100)
    assert result.returncode == 0, 'Actual Linux runtime failed; retain evidence and do not deploy'
    results = []
    for line in (run/'runtime.log').read_text(encoding='utf-8').splitlines():
        try:
            value = json.loads(line)
            if isinstance(value, dict) and value.get('status') == 'PASS_ACTUAL_LINUX_IMAGE_DATABASE_AUTHORITY_AND_STARTUP':
                results.append(value)
        except ValueError:
            pass
    assert len(results) == 1
    proof_path = release.ROOT/results[0]['result']
    proof = json.loads(proof_path.read_text())
    assert proof['source_sha256'] == fingerprint and proof['image_id'] == built['image_id']
    assert proof['application_startup_deadline_seconds'] == 20 and proof['actual_http_deadline_ms'] == 1000
    assert proof['underlying_check']['status'] == 'PASS_LOCAL_DATABASE_AUTHORITY_AND_ACTUAL_STARTUP'
    assert proof['version_bound_harness_sha256'] == sha(bound_path)
    assert any(item['check'] == 'startup_rejects_native_dispatch_column_leak' and item['status'] == 'PASS' for item in proof['underlying_check']['facts'])
    assert release.manifest() == manifest
    save(folder/'linux-runtime-result.json', proof)
    accepted = {**exported, 'status': 'PASS_LOCAL_NATIVE_LINUX_ARTIFACT_AND_RUNTIME_ONLY',
                'runtime_proof': proof_path.relative_to(release.ROOT).as_posix(), 'runtime_proof_sha256': sha(proof_path),
                'verified_loadable_image_ids': sorted({built['image_id'], exported['oci_config_digest']}),
                'deployed': False, 'provider_requests': 0, 'ssh_sessions': 0, 'wallet_created': False}
    save(folder/'accepted-image.json', accepted)
    print(json.dumps(accepted), flush=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('folder', type=Path)
    main(parser.parse_args().folder)
