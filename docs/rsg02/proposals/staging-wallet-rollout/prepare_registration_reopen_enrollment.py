"""Prepare exact-case enrollment controls; this module performs no external work."""
import json
import pathlib
import re
import uuid
import registration_reopen_release as release

OLD_CANDIDATE = '17ef648e-f797-4556-b96f-25e988862b78'
OLD_APPROVAL = '966e19b6-b420-4176-8bb7-eec2c8409635'
OLD_ENROLLMENT = 'c0337663-6346-4a2d-8739-2fe73091302d'
PREVIOUS = release.previous.approved.BASE / 'preparation-replacement-local/clock-domain-final-control'


def remote_source(config):
    text = (PREVIOUS / 'remote.py').read_text()
    substitutions = {
        '9b09c17c-2917-4a42-9f94-0e66b80e374a': OLD_APPROVAL,
        'ca25da64-0a28-4d4c-91d6-fcd2b32d3670': OLD_CANDIDATE,
        OLD_CANDIDATE: config['candidate_id'], OLD_APPROVAL: config['approval_id'],
        '73791aac-4585-4bf1-bef8-8f2f1e6c891e': config['restart_id'],
        'sha256:e3ba165dffbd54b2e5fd61a04c4793008bb6c09124008583b79d804426bd9337': config['image_id'],
        '26890f11bad8a1f7e6ae6fe3997ae6f73e222b656c4cfb73602a7936ca39b702': config['source_sha256'],
        'preparation69_63a3f4543eab448d81c3c0bf94f64485': config['rollout_operation']}
    text = re.sub('|'.join(re.escape(k) for k in substitutions), lambda m: substitutions[m[0]], text)
    for old, new in [('schema69', 'schema70'), ('SCHEMA69', 'SCHEMA70'),
                     ('enrollment69', 'enrollment70'), ('api69.compose.json', 'api70.compose.json'),
                     ("schema_version\") != 69", "schema_version\") != 70"),
                     ("success;')=='69'", "success;')=='70'"),
                     ('clock-domain-final', 'registration-reopen'),
                     ("'abandonment_id':ABANDONMENT", "'restart_id':ABANDONMENT"),
                     ('AZUMS_UNUSED_PREPARATION_REPLACEMENT_ENABLED', 'AZUMS_UNSIGNED_REGISTRATION_REOPEN_ENABLED'),
                     ('continuation-replace-preparation', 'continuation-reopen-registration'),
                     ('unused_preparation_replaced_not_armed', 'unsigned_registration_reopened_not_armed'),
                     ('turnkey_preparation_abandonments', 'turnkey_registration_reopens')]:
        text = text.replace(old, new)
    text = text.replace("'REPLACEMENT_ENABLED'))", "'REPLACEMENT_ENABLED','REOPEN_ENABLED'))")
    start = text.index('def verify_unused():\n')
    stop = text.index('\ndef start_watchdog(', start)
    verify = """def verify_unused():
    prior=BASE/'enrollment___OLD_CANDIDATE__'/'clock-domain-final'
    assert json.loads((prior/'closed.json').read_text())['status']=='PASS_ENROLLMENT_SCOPE_REMOVED'
    assert sql('SELECT count(*) FROM _sqlx_migrations WHERE success;')=='70'
    assert sql("SELECT turnkey_unsigned_registration_expired(a,e) FROM turnkey_continuation_approvals a JOIN native_wallet_enrollments e ON e.id='__OLD_ENROLLMENT__' WHERE a.id='"+PRIOR+"';")=='t'
    assert sql('SELECT count(*) FROM turnkey_registration_reopens;')=='0'
    assert sql("SELECT (SELECT count(*) FROM native_wallet_accounts WHERE organization_id='"+ORG+"')+(SELECT count(*) FROM native_wallet_enrollments WHERE manual_attempt_id='"+CANDIDATE+"')+(SELECT count(*) FROM turnkey_oneoff_creations WHERE id='"+CANDIDATE+"')+(SELECT count(*) FROM turnkey_continuation_approvals WHERE id='"+CONTINUATION+"' OR candidate_id='"+CANDIDATE+"');")=='0'
    assert sql("SELECT state||'|'||dispatch_attempts||'|'||(closed_at IS NOT NULL)::text FROM turnkey_oneoff_creations WHERE id='"+OLD+"';")=='unknown|1|true'

"""
    verify = verify.replace('__OLD_CANDIDATE__', OLD_CANDIDATE).replace('__OLD_ENROLLMENT__', OLD_ENROLLMENT)
    text = text[:start] + verify + text[stop:]
    # The old orchestration put a command deadline before a long user wait.
    # Start that command deadline after reading each bounded header instead.
    text = text.replace("    deadline=time.monotonic()+150\n    h=json.loads(sys.stdin.buffer.readline(65537))",
                        "    h=json.loads(sys.stdin.buffer.readline(65537))\n    deadline=time.monotonic()+150")
    assert "'restart_id':ABANDONMENT" in text
    assert 'continuation-replace-preparation' not in text
    assert config['candidate_id'] in text and OLD_ENROLLMENT in text
    compile(text, 'exact_registration_reopen_enrollment', 'exec')
    return text


def browser_source(config, binding_path):
    text = (PREVIOUS / 'browser.cjs').read_text()
    text = text.replace(OLD_CANDIDATE, config['candidate_id'])
    text = text.replace('/preparation-replacement-local/', '/registration-reopen-local/')
    text = text.replace('-clock-final', '-registration-reopen').replace('/clock-domain-final/', '/registration-reopen/')
    text = text.replace('founder_unfunded_17ef648e', 'founder_unfunded_' + config['candidate_id'][:8])
    start = text.index("const auth=JSON.parse(")
    stop = text.index('fs.mkdirSync(folder', start)
    verification = "const sha=p=>require('node:crypto').createHash('sha256').update(fs.readFileSync(p)).digest('hex');\n"
    verification += "const frozen=JSON.parse(fs.readFileSync(" + json.dumps(str(binding_path).replace('\\', '/')) + ",'utf8'));\n"
    verification += "assert.equal(frozen.status,'PREPARED_REGISTRATION_REOPEN_NOT_EXECUTED');assert.equal(frozen.candidate_id,candidate);\n"
    verification += "for(const [name,digest] of Object.entries(frozen.controls))assert.equal(sha(ROOT+'/'+name),digest);\n"
    text = text[:start] + verification + text[stop:]
    return text


def prepare(linux_folder):
    from registration_reopen_rollout import artifact, RUN
    report = artifact(linux_folder)
    installed = json.loads((RUN / 'install-result.json').read_text())
    assert installed['status'] == 'PASS_APPROVED_SCHEMA70_API_UPGRADE'
    installed_image = installed['result']['image_id']
    assert installed_image in report['verified_loadable_image_ids']
    execution = json.loads((RUN / 'execution.json').read_text())
    assert execution['source_sha256'] == report['source_sha256']
    folder = release.BASE / 'registration-enrollment-control'
    assert not folder.exists()
    folder.mkdir()
    release.helper.backup.protect_private(folder)
    config = {'status': 'PREPARED_REGISTRATION_REOPEN_NOT_EXECUTED',
              'candidate_id': str(uuid.uuid4()), 'approval_id': str(uuid.uuid4()), 'restart_id': str(uuid.uuid4()),
              'source_sha256': report['source_sha256'], 'image_id': installed_image,
              'rollout_operation': execution['operation'],
              'authority': 'Founder request reopen it then and standing direction to finish routine wallet work',
              'provider_creation_authorized': False, 'max_read_only_provider_queries': 8,
              'maximum_incremental_usd': '0.01', 'enrollment_scope_seconds_at_most': 900,
              'new_ssh_sessions_at_most': 1, 'old_enrollment_preserved': OLD_ENROLLMENT}
    remote = remote_source(config)
    browser = browser_source(config, folder / 'binding.json')
    (folder / 'remote.py').write_text(remote, encoding='utf-8', newline='\n')
    (folder / 'browser.cjs').write_text(browser, encoding='utf-8', newline='\n')
    config['controls'] = {p.relative_to(release.ROOT).as_posix(): release.helper.sha(p)
                          for p in [folder / 'remote.py', folder / 'browser.cjs', pathlib.Path(__file__)]}
    release.helper.controller.save(folder / 'binding.json', config)
    print(json.dumps({'status': config['status'], 'candidate_id': config['candidate_id'], 'provider_requests': 0}), flush=True)


if __name__ == '__main__':
    import sys
    prepare(pathlib.Path(sys.argv[1]))
