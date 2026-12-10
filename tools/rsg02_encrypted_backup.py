"""Prepare/test encrypted restore locally; real staging export requires its own approval."""
import argparse
import ctypes
from ctypes import wintypes
import datetime
import hashlib
import io
import json
import os
from pathlib import Path
import secrets
import shutil
import subprocess
import threading
import time
import uuid

from cryptography.exceptions import InvalidTag
from cryptography.hazmat.primitives.ciphers import Cipher, algorithms, modes
from rsg01_baseline import protect_private
from rsg02_release import ROOT, PACKET, ACCEPTED, fingerprint

PG = 'postgres:17@sha256:67f41722b7a8cbdb868a44a4995c846eddfdc2973bccb291ce937dce88ad5675'
MAGIC = b'AZUMS-RSG02-GCM-01\x00'
MAX_BYTES = 256 * 1024 * 1024
CHUNK = 65536
REMOTE = r'''
import json,subprocess,sys
try:
 c=json.loads(subprocess.check_output(['docker','inspect','azums-staging-postgres-1'],timeout=12))[0]
 labels=c['Config'].get('Labels',{});env=dict(x.split('=',1) for x in c['Config'].get('Env',[]) if '=' in x)
 assert labels.get('com.docker.compose.project')=='azums-staging'
 assert labels.get('com.docker.compose.service')=='postgres'
 assert c['State']['Running'] and c['Image']=='sha256:67f41722b7a8cbdb868a44a4995c846eddfdc2973bccb291ce937dce88ad5675'
 assert env.get('POSTGRES_USER')=='azums_staging' and env.get('POSTGRES_DB')=='azums_staging'
 p=subprocess.run(['docker','exec','-e','PGOPTIONS=-c default_transaction_read_only=on -c statement_timeout=120000 -c lock_timeout=5000','azums-staging-postgres-1','pg_dump','-U','azums_staging','-d','azums_staging','--format=custom','--no-owner','--no-acl','--lock-wait-timeout=5s'],stdout=sys.stdout.buffer,stderr=subprocess.PIPE,timeout=150)
 sys.exit(p.returncode)
except Exception:
 sys.exit(91)
'''


def sha(path):
    h = hashlib.sha256()
    with path.open('rb') as source:
        for chunk in iter(lambda: source.read(CHUNK), b''):
            h.update(chunk)
    return h.hexdigest()


def write(path, value):
    with path.open('x', encoding='utf-8') as sink:
        json.dump(value, sink, indent=2)
        sink.write('\n')


class Blob(ctypes.Structure):
    _fields_ = [('length', wintypes.DWORD), ('pointer', ctypes.POINTER(ctypes.c_ubyte))]


def dpapi(value, protect):
    if os.name != 'nt':
        raise RuntimeError('Current-user Windows DPAPI required; no plaintext-key fallback')
    buffer = ctypes.create_string_buffer(value)
    source = Blob(len(value), ctypes.cast(buffer, ctypes.POINTER(ctypes.c_ubyte)))
    target = Blob()
    api = ctypes.WinDLL('crypt32', use_last_error=True)
    kernel = ctypes.WinDLL('kernel32', use_last_error=True)
    kernel.LocalFree.argtypes = [ctypes.c_void_p]
    kernel.LocalFree.restype = ctypes.c_void_p
    if protect:
        function = api.CryptProtectData
        function.argtypes = [ctypes.POINTER(Blob), wintypes.LPCWSTR, ctypes.POINTER(Blob), ctypes.c_void_p, ctypes.c_void_p, wintypes.DWORD, ctypes.POINTER(Blob)]
        ok = function(ctypes.byref(source), 'Azums RSG02 staging backup', None, None, None, 1, ctypes.byref(target))
    else:
        function = api.CryptUnprotectData
        function.argtypes = [ctypes.POINTER(Blob), ctypes.c_void_p, ctypes.POINTER(Blob), ctypes.c_void_p, ctypes.c_void_p, wintypes.DWORD, ctypes.POINTER(Blob)]
        ok = function(ctypes.byref(source), None, None, None, None, 1, ctypes.byref(target))
    if not ok:
        raise RuntimeError('Current-user key protection failed; no secret emitted')
    try:
        return ctypes.string_at(target.pointer, target.length)
    finally:
        kernel.LocalFree(ctypes.cast(target.pointer, ctypes.c_void_p))


def encrypt(source, sink, key, limit=MAX_BYTES):
    header = MAGIC + secrets.token_bytes(12)
    worker = Cipher(algorithms.AES(key), modes.GCM(header[-12:])).encryptor()
    worker.authenticate_additional_data(header)
    sink.write(header)
    n = 0
    digest = hashlib.sha256()
    for chunk in iter(lambda: source.read(CHUNK), b''):
        n += len(chunk)
        if n > limit:
            raise RuntimeError('Export size bound exceeded')
        digest.update(chunk)
        sink.write(worker.update(chunk))
    sink.write(worker.finalize())
    sink.write(worker.tag)
    return {'plaintext_bytes': n, 'plaintext_sha256': digest.hexdigest()}


def decrypt_pass(source, key, sink=None, limit=MAX_BYTES):
    source.seek(0, os.SEEK_END)
    size = source.tell()
    header_size = len(MAGIC) + 12
    n = size - header_size - 16
    if n < 1 or n > limit:
        raise ValueError('Invalid archive length')
    source.seek(0)
    header = source.read(header_size)
    if not header.startswith(MAGIC):
        raise ValueError('Invalid archive header')
    source.seek(-16, os.SEEK_END)
    tag = source.read(16)
    source.seek(header_size)
    worker = Cipher(algorithms.AES(key), modes.GCM(header[-12:], tag)).decryptor()
    worker.authenticate_additional_data(header)
    digest = hashlib.sha256()
    remaining = n
    while remaining:
        chunk = source.read(min(CHUNK, remaining))
        if not chunk:
            raise ValueError('Truncated archive')
        remaining -= len(chunk)
        plain = worker.update(chunk)
        digest.update(plain)
        if sink is not None:
            sink.write(plain)
    last = worker.finalize()
    if sink is not None:
        sink.write(last)
    return {'plaintext_bytes': n, 'plaintext_sha256': digest.hexdigest()}


def verified_decrypt(source, key, sink):
    # Authenticate the entire archive before passing any bytes to pg_restore.
    before = decrypt_pass(source, key)
    after = decrypt_pass(source, key, sink)
    if before != after:
        raise RuntimeError('Archive changed during authenticated read')
    return after


def crypto_checks():
    key = secrets.token_bytes(32)
    protected = dpapi(key, True)
    assert protected != key and dpapi(protected, False) == key
    plain = secrets.token_bytes(CHUNK * 2 + 101)
    archive = io.BytesIO()
    facts = encrypt(io.BytesIO(plain), archive, key)
    restored = io.BytesIO()
    assert verified_decrypt(archive, key, restored) == facts and restored.getvalue() == plain
    encoded = archive.getvalue()
    bad = bytearray(encoded)
    bad[len(MAGIC) + 12 + 20] ^= 1
    denied = 0
    for raw, candidate in [(bytes(bad), key), (encoded[:-1], key), (encoded, secrets.token_bytes(32))]:
        output = io.BytesIO()
        try:
            verified_decrypt(io.BytesIO(raw), candidate, output)
        except (InvalidTag, ValueError):
            assert output.tell() == 0, 'Unauthenticated bytes reached restore sink'
            denied += 1
        else:
            raise AssertionError('Corrupt or wrong-key archive accepted')
    try:
        encrypt(io.BytesIO(b'x' * 32), io.BytesIO(), key, limit=31)
    except RuntimeError:
        pass
    else:
        raise AssertionError('Plaintext size limit bypassed')
    return {'current_user_dpapi_roundtrip': True, 'authenticated_roundtrip': True, 'corruption_truncation_wrong_key_denied_before_restore': denied, 'size_limit_enforced': True}


def restore(archive, key, folder, deadline, post_restore=None):
    from check_local_native_restore import snapshot
    import check_local_native_restore as recovery
    name = 'azums-rsg02-backup-' + uuid.uuid4().hex[:10]
    user = 'azums_rsg02_restore'
    recovery.USER = user
    ready = False
    started = False
    def command(args, **kwargs):
        seconds = min(kwargs.pop('timeout', 90), max(1, deadline - time.monotonic()))
        result = subprocess.run(args, timeout=seconds, capture_output=True, **kwargs)
        if result.returncode:
            raise RuntimeError('Isolated restore command failed; no raw database/credential output retained')
        return result
    try:
        command(['docker', 'image', 'inspect', PG])  # No implicit registry pull.
        env = {**os.environ, 'POSTGRES_PASSWORD': secrets.token_hex(32)}
        command(['docker', 'run', '--pull=never', '-d', '--name', name, '--network', 'none', '--label', 'azums.test=rsg02-encrypted-restore', '--memory', '1g', '--cpus', '1', '--pids-limit', '128', '--read-only', '--tmpfs', '/var/lib/postgresql/data:rw,nosuid,size=2147483648', '--tmpfs', '/var/run/postgresql:rw,nosuid,size=4194304', '--tmpfs', '/tmp:rw,nosuid,size=16777216', '-e', 'POSTGRES_PASSWORD', '-e', 'POSTGRES_USER=' + user, '-e', 'POSTGRES_DB=' + user, PG], env=env)
        started = True
        readiness_deadline = min(deadline, time.monotonic() + 90)
        while time.monotonic() < readiness_deadline:
            try:
                p = subprocess.run(['docker', 'exec', name, 'pg_isready', '-U', user, '-d', user], timeout=min(15, max(1, readiness_deadline-time.monotonic())), capture_output=True)
            except subprocess.TimeoutExpired:
                # A local Docker/initialization delay is not an external dispatch.
                continue
            if p.returncode == 0:
                ready = True
                break
            time.sleep(.3)
        if not ready:
            raise RuntimeError('Isolated PostgreSQL did not become ready')
        inspected = json.loads(command(['docker', 'inspect', name]).stdout)[0]
        assert inspected['HostConfig']['NetworkMode'] == 'none' and not inspected['HostConfig'].get('PortBindings')
        assert inspected['HostConfig']['Memory'] == 1073741824
        assert inspected['HostConfig']['NanoCpus'] == 1000000000
        assert inspected['Config']['Labels']['azums.test'] == 'rsg02-encrypted-restore'
        with archive.open('rb') as source:
            authenticated = decrypt_pass(source, key)
            process = subprocess.Popen(['docker', 'exec', '-i', name, 'pg_restore', '--no-owner', '--no-acl', '--exit-on-error', '-U', user, '-d', user], stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            timer = threading.Timer(max(1, deadline-time.monotonic()), process.kill)
            timer.start()
            try:
                actual = verified_decrypt(source, key, process.stdin)
                process.stdin.close()
                assert process.wait(timeout=max(1, deadline-time.monotonic())) == 0, 'Isolated pg_restore rejected archive'
                assert actual == authenticated
            finally:
                timer.cancel()
                if process.poll() is None:
                    process.kill()
                    process.wait()
        # Bound the existing digest helper's commands too; it emits hashes/counts only.
        def bounded(args, **kwargs):
            kwargs['timeout'] = min(60, max(1, deadline-time.monotonic()))
            return subprocess.run(args, **kwargs)
        original = recovery.command
        def digest_command(args, **kwargs):
            kwargs['check'] = True
            return bounded(args, **kwargs)
        recovery.command = digest_command
        try:
            facts = snapshot(name)
        finally:
            recovery.command = original
        size = command(['docker', 'exec', name, 'psql', '-XqAt', '-U', user, '-d', user, '-c', 'SELECT pg_database_size(current_database())']).stdout.decode().strip()
        assert int(size) < 2 * 1024**3
        extra = post_restore(name, user, facts) if post_restore else None
        return {'tables': facts['tables'], 'sequences_sha256': facts['sequences_sha256'], 'database_bytes': int(size), 'network': 'none', 'published_ports': False, 'memory_limit_bytes': 1073741824, 'data_tmpfs_limit_bytes': 2147483648, 'cpu_limit': 1, 'application_or_workers_started': False, 'post_restore_probe': extra}
    finally:
        if started:
            # Only the exact random, labelled container created by this call is removed.
            checked = subprocess.run(['docker', 'inspect', '--format', '{{index .Config.Labels "azums.test"}}', name], capture_output=True, text=True, timeout=10)
            if checked.returncode == 0 and checked.stdout.strip() == 'rsg02-encrypted-restore':
                subprocess.run(['docker', 'stop', '--time', '5', name], capture_output=True, timeout=15, check=True)
                subprocess.run(['docker', 'rm', '-v', name], capture_output=True, timeout=15, check=True)


def scope():
    return {'operation': 'one guarded read-only staging pg_dump to encrypted local archive; isolated local PostgreSQL restore', 'remote_script_sha256': hashlib.sha256(REMOTE.encode()).hexdigest(), 'max_plaintext_bytes': MAX_BYTES, 'ssh_deadline_seconds': 180, 'restore_deadline_seconds': 900, 'provider_requests': 0, 'host_mutations': False, 'real_staging_data_export_requires_explicit_approval': True, 'expected_additional_cost': '0 beyond existing hosting', 'historical_record_decryption_tested': False}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    group = parser.add_mutually_exclusive_group()
    group.add_argument('--local-proof', action='store_true')
    group.add_argument('--execute', action='store_true')
    parser.add_argument('--approval-reference')
    args = parser.parse_args()
    if not args.local_proof and not args.execute:
        print(json.dumps(scope(), indent=2))
        return
    if args.execute:
        assert args.approval_reference, 'Explicit staging data-export approval required; engineering assignment is insufficient'
    base = args.folder.resolve()
    assert base.is_relative_to(ROOT / '.local/rsg02')
    accepted = json.loads((PACKET / 'source-hashes.json').read_text())
    assert fingerprint(accepted) == ACCEPTED and all(sha(ROOT / name) == digest for name, digest in accepted.items())
    assert shutil.disk_usage(ROOT).free > 3 * 1024**3, 'Minimum local disk headroom unavailable'
    checks = crypto_checks()
    operator_sha256 = sha(Path(__file__))
    runid = ('local-backup-proof-' if args.local_proof else 'staging-backup-') + uuid.uuid4().hex[:10]
    folder = base / runid
    folder.mkdir()
    protect_private(folder)
    vault = base / 'backup-key-vault'
    vault.mkdir(exist_ok=True)
    protect_private(vault)
    key = secrets.token_bytes(32)
    keyfile = vault / (runid + '.dpapi')
    keyfile.write_bytes(dpapi(key, True))
    assert dpapi(keyfile.read_bytes(), False) == key
    archive = folder / 'database.pgcustom.azenc'
    begin = time.monotonic()
    status = 'FAIL'
    export = None
    restored = None
    try:
        print(json.dumps({'operation': runid, 'stage': 'authenticated_encryption', 'vps_used': bool(args.execute)}), flush=True)
        if args.local_proof:
            original = json.loads((PACKET / 'validation.json').read_text())
            baseline_path = ROOT / original['restore_validation']
            baseline = json.loads(baseline_path.read_text())
            plain = baseline_path.parent / 'private-financial-backup.dump'
            assert baseline['status'] == 'PASS' and sha(plain) == baseline['backup_sha256']
            with plain.open('rb') as source, archive.open('xb') as sink:
                export = encrypt(source, sink, key)
            assert export['plaintext_sha256'] == baseline['backup_sha256']
        else:
            # Durable attempt marker precedes dispatch. Never overwrite or automatically retry.
            write(folder / 'dispatch.json', {'status': 'DISPATCHING_ONCE', 'approval_reference': args.approval_reference, 'scope': scope()})
            state = json.loads((ROOT / '.local/launch/ssh-state.json').read_text())
            prior = json.loads((base / 'host-inventory.json').read_text())
            assert state['host'] == prior['scope']['destination'] and state['user'] == prior['scope']['account']
            client = Path(os.environ['SYSTEMROOT']) / 'System32/OpenSSH/ssh.exe'
            command = [str(client), '-F', 'NUL', '-T', '-o', 'BatchMode=yes', '-o', 'StrictHostKeyChecking=yes', '-o', 'UserKnownHostsFile=' + str(ROOT / '.local/deploy-keys/known_hosts'), '-o', 'GlobalKnownHostsFile=NUL', '-o', 'UpdateHostKeys=no', '-o', 'IdentitiesOnly=yes', '-o', 'IdentityAgent=none', '-o', 'ForwardAgent=no', '-o', 'ClearAllForwardings=yes', '-o', 'ConnectionAttempts=1', '-o', 'ConnectTimeout=12', '-i', state['private_key'], state['user']+'@'+state['host'], 'python3 -']
            process = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
            stderr_digest = hashlib.sha256()
            def drain():
                for part in iter(lambda: process.stderr.read(CHUNK), b''):
                    stderr_digest.update(part)
            reader = threading.Thread(target=drain, daemon=True)
            reader.start()
            timer = threading.Timer(180, process.kill)
            timer.start()
            try:
                process.stdin.write(REMOTE.encode())
                process.stdin.close()
                with archive.open('xb') as sink:
                    export = encrypt(process.stdout, sink, key)
                assert process.wait(timeout=5) == 0, 'Staging export failed; no automatic retry'
                reader.join(timeout=5)
                assert not reader.is_alive(), 'SSH stderr stream did not close'
                assert export['plaintext_bytes'] > 5
                export['stderr_sha256'] = stderr_digest.hexdigest()
            finally:
                timer.cancel()
                if process.poll() is None:
                    process.kill()
                    process.wait()
        with archive.open('rb') as source:
            assert decrypt_pass(source, key) == {k: export[k] for k in ('plaintext_bytes', 'plaintext_sha256')}
        print(json.dumps({'operation': runid, 'stage': 'isolated_postgres_restore', 'provider_requests': 0}), flush=True)
        restored = restore(archive, key, folder, time.monotonic()+900)
        if args.local_proof:
            assert restored['tables'] == baseline['snapshot']['tables']
            assert restored['sequences_sha256'] == baseline['snapshot']['sequences_sha256']
            status = 'PASS_LOCAL_SYNTHETIC_ENCRYPTED_RESTORE'
        else:
            status = 'PASS_EXECUTED_STAGING_DATABASE_EXPORT_AND_LOCAL_RESTORE_ONLY'
    finally:
        result = {'status': status, 'failure_type': type(__import__('sys').exc_info()[1]).__name__ if __import__('sys').exc_info()[1] is not None else None, 'operation': runid, 'observed_utc': datetime.datetime.now(datetime.timezone.utc).isoformat(), 'source_sha256': ACCEPTED, 'operator_sha256': operator_sha256, 'operator_unchanged_during_run': operator_sha256 == sha(Path(__file__)), 'scope': scope(), 'approval_reference': args.approval_reference, 'vps_used': bool(args.execute), 'provider_requests': 0, 'host_changes': False, 'actual_staging_records_copied': bool(args.execute), 'crypto_checks': checks, 'key_protection': 'Windows DPAPI CurrentUser, UI forbidden; separate private vault directory', 'encrypted_archive_sha256': sha(archive) if archive.exists() else None, 'export': export, 'restore': restored, 'elapsed_seconds': round(time.monotonic()-begin, 3), 'limitations': ['No application/worker, identity-key export, login/decryption or older-binary rollback test.', 'No production RPO/RTO or independent/offline key-custody claim.', 'A pg_dump-consistent archive is restored; no simultaneous source row-digest snapshot was captured for live staging.', 'Current-user DPAPI cannot protect against compromise of that logged-in Windows profile.']}
        write(folder / 'validation.json', result)
        print(json.dumps({'status': status, 'result': str((folder/'validation.json').relative_to(ROOT)), 'vps_used': bool(args.execute), 'provider_requests': 0}), flush=True)


if __name__ == '__main__':
    main()
