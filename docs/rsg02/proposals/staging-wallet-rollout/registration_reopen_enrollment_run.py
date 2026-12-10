"""One finite, genuine founder registration session; no provider creation method."""
import argparse
import datetime
import hashlib
import json
import pathlib
import queue
import shlex
import subprocess
import threading
import time
import registration_reopen_release as release
import wallet_foreground
from recovery_install import LOADER

CONTROL = release.BASE / 'registration-enrollment-control'


def binding():
    value = json.loads((CONTROL / 'binding.json').read_text())
    assert value['status'] == 'PREPARED_REGISTRATION_REOPEN_NOT_EXECUTED'
    assert value['provider_creation_authorized'] is False
    assert all(release.helper.sha(release.ROOT / name) == digest for name, digest in value['controls'].items())
    return value


def paths(value):
    cid = value['candidate_id']
    return (release.BASE / ('customer-enrollment-' + cid + '-registration-reopen'),
            release.BASE / ('enrollment-' + cid) / 'registration-reopen')


def browser_command(action):
    value = binding()
    browser, _ = paths(value)
    assert action in ('status', 'focus', 'capture', 'begin', 'verify_saved', 'close')
    assert browser.is_dir()
    key = str(time.time_ns())
    release.helper.controller.save(browser / (key + '.command.json'), {'action': action})
    end = time.monotonic() + 25
    while time.monotonic() < end:
        result = browser / (key + '.result.json')
        if result.exists():
            out = json.loads(result.read_text())
            assert out['status'] == 'complete', 'Browser action held; reconcile before retry'
            return out['result']
        time.sleep(.15)
    raise TimeoutError('Browser command result unknown; no automatic retry')


def browser_proof():
    value = binding()
    browser, _ = paths(value)
    browser_command('status')
    state = json.loads((browser / 'public-state.json').read_text())
    wallet_foreground.FOLDER = browser
    foreground = wallet_foreground.measure()
    epoch = lambda stamp: int(datetime.datetime.fromisoformat(stamp.replace('Z', '+00:00')).timestamp())
    proof = {k: state[k] for k in ('owner_id', 'organization_id', 'founder_authenticated',
                                 'mfa_verified', 'workspace_member', 'browser_pid')}
    proof['observed_epoch'] = epoch(state['observed_utc'])
    foreground['observed_epoch'] = epoch(foreground['observed_utc'])
    assert all(proof[k] is True for k in ('founder_authenticated', 'mfa_verified', 'workspace_member'))
    assert proof['owner_id'] == '163af4f1-ed18-4aad-ba8f-a791e2464c2e'
    assert proof['organization_id'] == 'ecf48dc3-0ae8-4f64-b59a-14350d0b6dd8'
    assert foreground['foreground_matches_controlled_chrome'] is True
    assert foreground['controlled_browser_pid'] == proof['browser_pid']
    assert 0 <= int(time.time()) - proof['observed_epoch'] <= 10
    assert 0 <= int(time.time()) - foreground['observed_epoch'] <= 5
    return {'browser': proof, 'foreground': foreground}


def header(action, value):
    return {'action': action, 'candidate_id': value['candidate_id'],
            'founder_approval_sha256': release.helper.sha(release.BASE / 'authorization.json'),
            'rollout_operation': value['rollout_operation'],
            'foundation_operation': 'foundation_continuation_9d4e66ebd0cd'}


def serve(directory_resume=False):
    value = binding()
    browser_proof()  # No SSH reservation or short scope until this passes.
    _, run = paths(value)
    public_run = run
    remote = (CONTROL / 'remote.py').read_bytes()
    previous_failure = None
    if directory_resume:
        failure = json.loads((run / 'remote-held-result.json').read_text())
        outcome = json.loads((run / 'session-result.json').read_text())
        assert failure['phase'] == 'header' and failure['failure_type'] == 'FileNotFoundError'
        assert failure['origin_function'] == 'mkdir' and failure['provider_creation_submitted'] is False
        assert outcome['statuses'] == ['HELD_NO_RETRY'] and outcome['exit_code'] == 1
        assert not any((run / name).exists() for name in ('open-result.json', 'freeze-result.json', 'frozen-plan.json'))
        needle = b'folder.mkdir(mode=0o700)'
        assert remote.count(needle) == 1
        # The failed mkdir is before baseline_preflight, watchdog, DB mutation
        # and every provider read. Retain its records and use a new local budget.
        remote = remote.replace(needle, b'folder.mkdir(mode=0o700,parents=True)')
        compile(remote, 'registration_reopen_directory_repair', 'exec')
        previous_failure = release.helper.sha(run / 'remote-held-result.json')
        run = run / 'directory-preflight-resume'
    assert not run.exists()
    run.mkdir(parents=True)
    release.helper.backup.protect_private(run)
    end_epoch = int(time.time()) + 1200
    release.helper.controller.save(run / 'execution.json', {'deadline_epoch': end_epoch,
        'ssh_sessions_at_most': 1, 'provider_read_queries_at_most': 8, 'incremental_usd_ceiling': '0.01',
        'provider_creation_authorized': False, 'authority': value['authority'],
        'prior_header_failure_sha256': previous_failure, 'remote_sha256': hashlib.sha256(remote).hexdigest()})
    if directory_resume:
        with (run / 'corrected-remote.py').open('xb') as output:
            output.write(remote)
    release.helper.controller.save(run / 'ssh-1-reserved.json', {'state': 'RESERVED_ONCE_NO_RETRY'})
    command = release.helper.controller.ssh_args() + ['python3 -c ' + shlex.quote(LOADER)]
    process = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    events = queue.Queue(maxsize=12)
    errors = []
    stderr = hashlib.sha256()
    def read():
        try:
            while True:
                line = process.stdout.readline(100001)
                if not line:
                    break
                assert len(line) <= 100000
                events.put(json.loads(line), timeout=1)
        except BaseException as error:
            errors.append(type(error).__name__)
        finally:
            try:
                events.put(None, timeout=1)
            except queue.Full:
                errors.append('bounded_output_overflow')
    def readerr():
        for block in iter(lambda: process.stderr.read(4096), b''):
            stderr.update(block)
    reader = threading.Thread(target=read, daemon=True)
    error_reader = threading.Thread(target=readerr, daemon=True)
    reader.start()
    error_reader.start()
    def write(item):
        process.stdin.write(json.dumps(item).encode() + b'\n')
        process.stdin.flush()
    statuses = []
    closed = False
    proof_sent = False
    next_sent = False
    scope_end = None
    try:
        process.stdin.write(remote.hex().encode() + b'\n')
        write(header('open', value))
        while time.time() < end_epoch:
            try:
                event = events.get(timeout=.2)
            except queue.Empty:
                event = 'WAITING'
            if event is None:
                break
            if event != 'WAITING':
                status = event.get('status')
                statuses.append(status)
                if status == 'NEED_FRESH_BROWSER_PROOF':
                    assert not proof_sent and event['candidate_id'] == value['candidate_id']
                    proof = browser_proof()
                    proof.update(nonce=event['nonce'], candidate_id=value['candidate_id'], local_verified_epoch=int(time.time()))
                    proof_sent = True
                    write(proof)
                elif status == 'PASS_ONE_CUSTOMER_ENROLLMENT_WINDOW_OPEN':
                    release.helper.controller.save(run / 'open-result.json', event)
                    if directory_resume:
                        # The running, unchanged browser reads this public
                        # handoff path. It has never existed for the held run.
                        release.helper.controller.save(public_run / 'open-result.json', event)
                    scope_end = time.monotonic() + event['remaining_seconds'] - 20
                    print(json.dumps(event), flush=True)
                elif status == 'PASS_CUSTOMER_INTENT_FROZEN_NOT_ARMED':
                    release.helper.controller.save(run / 'freeze-result.json', event)
                    release.helper.controller.save(run / 'frozen-plan.json', event['plan'])
                    print(json.dumps({k: v for k, v in event.items() if k != 'plan'}), flush=True)
                elif status == 'PASS_ENROLLMENT_SCOPE_REMOVED':
                    release.helper.controller.save(run / 'close-result.json', event)
                    closed = True
                    print(json.dumps(event), flush=True)
                else:
                    release.helper.controller.save(run / 'remote-held-result.json', event)
                    print(json.dumps(event), flush=True)
            if scope_end is not None and not next_sent:
                files = sorted(run.glob('*.command.json'))
                if files:
                    pending = json.loads(files[0].read_text())
                    assert pending['action'] in ('freeze', 'close')
                    next_sent = True
                    write(header(pending['action'], value))
                elif time.monotonic() >= scope_end:
                    next_sent = True
                    write(header('close', value))
        if process.poll() is None:
            if not process.stdin.closed:
                process.stdin.close()
            process.wait(timeout=120)
        assert not errors and process.returncode == 0 and closed
    finally:
        if process.poll() is None:
            process.kill()
            process.wait(timeout=5)
        if not process.stdin.closed:
            process.stdin.close()
        reader.join(timeout=2)
        error_reader.join(timeout=2)
        process.stdout.close()
        process.stderr.close()
        result = {'status': 'PASS_FINITE_ENROLLMENT_SESSION_CLOSED' if closed and process.returncode == 0 else 'HELD_NO_RETRY',
                  'exit_code': process.returncode, 'statuses': statuses, 'closed': closed,
                  'new_ssh_sessions': 1, 'stderr_sha256': stderr.hexdigest(), 'provider_creation_submitted': False}
        release.helper.controller.save(run / 'session-result.json', result)
        print(json.dumps(result), flush=True)


def main(action):
    if action == 'scope':
        print(json.dumps({'status': 'INERT', 'provider_creation_authorized': False}))
        return
    value = binding()
    browser, run = paths(value)
    if action == 'browser-open':
        assert not browser.exists()
        subprocess.run(['node', str(CONTROL / 'browser.cjs'), '--open'], check=True)
    elif action in ('serve', 'resume-directory'):
        serve(directory_resume=action == 'resume-directory')
    elif action in ('freeze', 'close-scope'):
        command = 'close' if action == 'close-scope' else action
        if (run / 'directory-preflight-resume').exists():
            run = run / 'directory-preflight-resume'
        release.helper.controller.save(run / (str(time.time_ns()) + '.command.json'), {'action': command})
        print(json.dumps({'status': 'QUEUED_EXISTING_SESSION', 'action': command}), flush=True)
    elif action == 'proof':
        print(json.dumps(browser_proof()), flush=True)
    else:
        print(json.dumps(browser_command(action)), flush=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('action', nargs='?', default='scope',
                        choices=['scope', 'browser-open', 'serve', 'resume-directory', 'freeze', 'close-scope', 'proof',
                                 'status', 'focus', 'capture', 'begin', 'verify_saved', 'close'])
    main(parser.parse_args().action)
