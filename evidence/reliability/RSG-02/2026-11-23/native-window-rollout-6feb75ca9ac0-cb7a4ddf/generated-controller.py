def execute(action, folder):
    report = artifact(folder)
    if action == 'backup':
        assert not RUN.exists()
        RUN.mkdir()
        release.helper.backup.protect_private(RUN)
        start = datetime.datetime.now(datetime.timezone.utc)
        release.helper.controller.save(RUN / 'execution.json', {
            'operation': 'preparation72_' + uuid.uuid4().hex,
            'started_utc': start.isoformat(), 'deadline_utc': (start + datetime.timedelta(seconds=1800)).isoformat(),
            'authority': 'Exact founder execution decision '+decision['decision_reference'],
            'authorization_kind': 'Explicit source-bound staging-only rollout approval', 'request_sha256': decision['request_sha256'],
            'max_ssh_sessions': 3, 'provider_requests': 0, 'wallet_creation_authorized': False,
            'scope': 'One encrypted staging backup/local restore, schema71-to72 native-window foundation API-only repair, preserve Lovable UI and paused workers',
            'source_sha256': report['source_sha256'], 'image_id': report['image_id']})
    execution = json.loads((RUN / 'execution.json').read_text())
    deadline = datetime.datetime.fromisoformat(execution['deadline_utc'])
    remaining = (deadline - datetime.datetime.now(datetime.timezone.utc)).total_seconds()
    assert remaining > (1200 if action == 'backup' else 0)
    assert execution['source_sha256'] == report['source_sha256'] and execution['image_id'] == report['image_id']
    slot = len(list(RUN.glob('ssh-*-reserved.json'))) + 1
    assert slot <= 3
    release.helper.controller.save(RUN / ('ssh-' + str(slot) + '-reserved.json'),
                                   {'action': action, 'reserved_once_no_retry': True, 'provider_requests': 0})
    code = program(report)
    header = {'action': action, 'operation': execution['operation'], 'deadline_utc': deadline.isoformat(),
              'foundation_operation': 'foundation_continuation_9d4e66ebd0cd'}
    command = release.helper.controller.ssh_args() + ['python3 -c ' + shlex.quote(LOADER)]
    if action == 'backup':
        backup = release.helper.backup
        vault = BASE / 'rollout-key-vault'
        vault.mkdir(exist_ok=True)
        backup.protect_private(vault)
        key = secrets.token_bytes(32)
        keypath = vault / (execution['operation'] + '.dpapi')
        with keypath.open('xb') as out:
            out.write(backup.dpapi(key, True))
        assert backup.dpapi(keypath.read_bytes(), False) == key
        archive = RUN / 'database.pgcustom.azenc'
        result = {'status': 'FAIL_OR_UNCERTAIN_NO_RETRY', 'provider_requests': 0}
        try:
            result['export'] = transport.export(command, code.hex().encode() + b'\n' + json.dumps(header).encode() + b'\n', archive, key, seconds=300)
            import time
            probe = clone.make_probe(RUN, time.monotonic() + 900, report['image_id'])
            result['restore'] = backup.restore(archive, key, RUN, time.monotonic() + 900, post_restore=probe)
            proof = result['restore']['post_restore_probe']
            assert proof['migrations_before'] == 71 and proof['migrations_after'] == 72
            assert proof['original_column_values_unchanged'] and proof['original_sequences_unchanged']
            result.update(status='PASS_FRESH_ENCRYPTED_BACKUP_AND_LOCAL_SCHEMA72_PROOF', archive_sha256=backup.sha(archive))
        except transport.ExportFailure as error:
            result['transport'] = error.facts
        finally:
            release.helper.controller.save(RUN / 'backup-result.json', result)
            print(json.dumps({'status': result['status'], 'provider_requests': 0}), flush=True)
        assert result['status'] == 'PASS_FRESH_ENCRYPTED_BACKUP_AND_LOCAL_SCHEMA72_PROOF'
        return
    if action == 'install':
        backup = json.loads((RUN / 'backup-result.json').read_text())
        assert backup['status'] == 'PASS_FRESH_ENCRYPTED_BACKUP_AND_LOCAL_SCHEMA72_PROOF'
        assert release.helper.sha(RUN / 'database.pgcustom.azenc') == backup['archive_sha256']
        header['clone_before_snapshot'] = {name: backup['restore'][name] for name in ('tables', 'sequences_sha256')}
    payload = code.hex().encode() + b'\n' + json.dumps(header).encode() + b'\n'
    if action == 'install':
        payload += (ROOT / report['archive']).read_bytes()
    result = {'status': 'FAIL_OR_UNCERTAIN_NO_RETRY', 'provider_requests': 0}
    try:
        process = subprocess.run(command, input=payload, capture_output=True, timeout=min(600 if action == 'install' else 180, remaining))
        result.update(exit_code=process.returncode, stderr_sha256=hashlib.sha256(process.stderr).hexdigest())
        assert len(process.stdout) <= 100000
        if process.returncode == 0:
            result['result'] = json.loads(process.stdout)
            result['status'] = result['result']['status']
    finally:
        release.helper.controller.save(RUN / (action + '-result.json'), result)
        print(json.dumps(result), flush=True)
