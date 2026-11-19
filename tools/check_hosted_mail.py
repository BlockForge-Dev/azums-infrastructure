"""Isolated real API/PostgreSQL/TLS-SMTP regression. No email leaves localhost.

Creates a fresh QA container and ignored secrets; preserves all database volumes.
Run after `cargo build --bin azums-api --locked`.
"""
from pathlib import Path
from datetime import datetime, timezone
from email import policy
from email.parser import BytesParser
import asyncio
import base64
import hashlib
import http.cookiejar
import json
import os
import re
import secrets
import shutil
import socket
import ssl
import subprocess
import urllib.error
import urllib.request
import uuid

ROOT = Path(__file__).resolve().parents[1]


def free_port():
    with socket.socket() as connection:
        connection.bind(('127.0.0.1', 0))
        return connection.getsockname()[1]


class MailFixture:
    def __init__(self, password):
        self.password = password
        self.messages = []
        self.authenticated = 0
        self.drop_ack = False

    async def handle(self, reader, writer):
        sender = None
        recipient = None
        authorized = False

        async def reply(value):
            writer.write((value + '\r\n').encode())
            await writer.drain()

        try:
            await reply('220 localhost isolated TLS mail fixture')
            while not reader.at_eof():
                raw = await asyncio.wait_for(reader.readline(), 30)
                if not raw:
                    break
                line = raw.decode().rstrip('\r\n')
                command = line.split(' ', 1)[0].upper()
                if command in ['EHLO', 'HELO']:
                    await reply('250-localhost\r\n250-AUTH PLAIN\r\n250 SIZE 65536')
                elif line.upper().startswith('AUTH PLAIN '):
                    parts = base64.b64decode(line.split(' ', 2)[2]).split(b'\0')
                    authorized = parts[-2:] == [b'founder@getazums.com', self.password.encode()]
                    self.authenticated += int(authorized)
                    await reply('235 Authenticated' if authorized else '535 Rejected')
                elif command == 'NOOP':
                    await reply('250 OK')
                elif command == 'MAIL' and authorized:
                    sender = re.search(r'<([^>]+)>', line).group(1).lower()
                    await reply('250 OK' if sender == 'support@getazums.com' else '550 Rejected')
                elif command == 'RCPT' and authorized:
                    recipient = re.search(r'<([^>]+)>', line).group(1).lower()
                    await reply('250 OK')
                elif command == 'DATA' and authorized and sender and recipient:
                    await reply('354 Send message')
                    chunks = []
                    while True:
                        chunk = await asyncio.wait_for(reader.readline(), 30)
                        if chunk == b'.\r\n':
                            break
                        if not chunk or sum(map(len, chunks)) > 65536:
                            raise ValueError('Invalid fixture DATA')
                        chunks.append(chunk[1:] if chunk.startswith(b'..') else chunk)
                    message = BytesParser(policy=policy.default).parsebytes(b''.join(chunks))
                    self.messages.append({'id': str(message['Message-ID']), 'recipient': recipient, 'body': message.get_content(), 'tls': writer.get_extra_info('ssl_object') is not None, 'reply_to': str(message['Reply-To']), 'subject': str(message['Subject'])})
                    if recipient == 'mail-unknown@getazums.com' or self.drop_ack:
                        self.drop_ack = False
                        # The provider accepted DATA, but its final ACK is lost.
                        writer.close()
                        return
                    await reply('250 Accepted by isolated fixture')
                elif command == 'RSET':
                    sender = recipient = None
                    await reply('250 Reset')
                elif command == 'QUIT':
                    await reply('221 Bye')
                    break
                else:
                    await reply('500 Unsupported fixture command')
        except (ConnectionError, asyncio.TimeoutError, ValueError):
            pass
        finally:
            writer.close()


async def main(website=False, enrollment=False):
    subprocess.run(['cargo', 'build', '--bin', 'azums-api', '--locked', '--offline'], cwd=ROOT, check=True)
    run_id = uuid.uuid4().hex[:8]
    folder = ROOT / '.local/hosted-mail-qa' / run_id
    folder.mkdir(parents=True, mode=0o700)
    if os.name == 'nt':
        owner = subprocess.check_output(['whoami'], text=True).strip()
        subprocess.run(['icacls', str(folder), '/inheritance:r', '/grant:r', owner + ':(OI)(CI)F', 'SYSTEM:(OI)(CI)F'], check=True, stdout=subprocess.DEVNULL)
    database_password = secrets.token_hex(32)
    smtp_password = secrets.token_hex(16)
    for name, value in {'postgres_password': database_password, 'smtp_password': smtp_password, 'sandbox_token': secrets.token_hex(32), 'identity_key': secrets.token_hex(32)}.items():
        (folder / name).write_text(value, encoding='utf-8')
    database_port, api_port, smtp_port = free_port(), free_port(), free_port()
    (folder / 'database_url').write_text(f'postgres://azums_mail_qa:{database_password}@127.0.0.1:{database_port}/azums_mail_qa', encoding='utf-8')
    origin = f'http://127.0.0.1:{api_port}'
    container = 'azums-mail-qa-' + run_id
    images = re.findall(r'^\s*image:\s*(postgres:\S+@sha256:[0-9a-f]{64})\s*$', (ROOT / 'compose.yaml').read_text(), re.MULTILINE)
    assert len(images) == 1
    subprocess.run(['docker', 'run', '-d', '--name', container, '--label', 'azums.test=hosted-mail', '-p', f'127.0.0.1:{database_port}:5432', '-e', 'POSTGRES_USER=azums_mail_qa', '-e', 'POSTGRES_DB=azums_mail_qa', '-e', 'POSTGRES_PASSWORD_FILE=/run/secrets/password', '--mount', f'type=bind,source={folder / "postgres_password"},target=/run/secrets/password,readonly', images[0]], check=True, stdout=subprocess.DEVNULL)

    def sql(query):
        return subprocess.check_output(['docker', 'exec', container, 'psql', '-U', 'azums_mail_qa', '-d', 'azums_mail_qa', '-At', '-v', 'ON_ERROR_STOP=1', '-c', query], text=True, stderr=subprocess.DEVNULL).strip()

    processes, handles = [], []
    server = None
    try:
        for attempt in range(40):
            try:
                ready = await asyncio.to_thread(subprocess.run, ['docker', 'exec', container, 'pg_isready', '-h', '127.0.0.1', '-U', 'azums_mail_qa', '-d', 'azums_mail_qa'], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
                if ready.returncode == 0 and await asyncio.to_thread(sql, 'SELECT 1') == '1':
                    break
            except subprocess.CalledProcessError:
                pass
            await asyncio.sleep(.5)
        else:
            raise RuntimeError('Isolated QA PostgreSQL did not start')
        openssl = shutil.which('openssl') or str(Path('C:/Program Files/Git/usr/bin/openssl.exe'))
        subprocess.run([openssl, 'req', '-x509', '-newkey', 'rsa:2048', '-nodes', '-days', '2', '-keyout', str(folder / 'ca.key'), '-out', str(folder / 'ca.crt'), '-subj', '/CN=Azums local SMTP test CA', '-addext', 'basicConstraints=critical,CA:TRUE', '-addext', 'keyUsage=critical,keyCertSign,cRLSign'], check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        subprocess.run([openssl, 'req', '-newkey', 'rsa:2048', '-nodes', '-keyout', str(folder / 'smtp.key'), '-out', str(folder / 'smtp.csr'), '-subj', '/CN=localhost'], check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        (folder / 'server.ext').write_text('basicConstraints=critical,CA:FALSE\nsubjectAltName=DNS:localhost,IP:127.0.0.1\nextendedKeyUsage=serverAuth\nkeyUsage=critical,digitalSignature,keyEncipherment\n')
        subprocess.run([openssl, 'x509', '-req', '-in', str(folder / 'smtp.csr'), '-CA', str(folder / 'ca.crt'), '-CAkey', str(folder / 'ca.key'), '-set_serial', '1', '-days', '2', '-out', str(folder / 'smtp.crt'), '-extfile', str(folder / 'server.ext')], check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        tls = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        tls.minimum_version = ssl.TLSVersion.TLSv1_2
        tls.load_cert_chain(folder / 'smtp.crt', folder / 'smtp.key')
        fixture = MailFixture(smtp_password)
        server = await asyncio.start_server(fixture.handle, '127.0.0.1', smtp_port, ssl=tls)
        env = {k: v for k, v in os.environ.items() if not k.startswith('AZUMS_')}
        env.update(AZUMS_ENV='local', AZUMS_API_BIND=f'127.0.0.1:{api_port}', AZUMS_BROWSER_ORIGIN=origin, AZUMS_DATABASE_URL_FILE=str(folder / 'database_url'), AZUMS_SANDBOX_TOKEN_FILE=str(folder / 'sandbox_token'), AZUMS_IDENTITY_KEY_FILE=str(folder / 'identity_key'), AZUMS_MAIL_DELIVERY='smtp', AZUMS_SMTP_HOST='localhost', AZUMS_SMTP_PORT=str(smtp_port), AZUMS_SMTP_FIXTURE_CA_FILE=str(folder / 'ca.crt'), AZUMS_SMTP_USERNAME='founder@getazums.com', AZUMS_SMTP_FROM='support@getazums.com', AZUMS_SMTP_PASSWORD_FILE=str(folder / 'smtp_password'), AZUMS_MAIL_RECIPIENTS='mail-accepted@getazums.com,mail-expired@getazums.com,mail-superseded@getazums.com,mail-unknown@getazums.com,mail-crashed@getazums.com')
        binary = Path(os.environ.get('CARGO_TARGET_DIR', ROOT/'target')) / ('debug/azums-api.exe' if os.name == 'nt' else 'debug/azums-api')
        if website: env['AZUMS_WEBSITE_LEADS_ENABLED']='true'

        def start(label, *args):
            handle = (folder / (label + '.log')).open('w', encoding='utf-8')
            handles.append(handle)
            process = subprocess.Popen([str(binary), *args], env=env, stdout=handle, stderr=handle)
            processes.append(process)
            return process

        api = start('api')
        for attempt in range(80):
            if api.poll() is not None:
                raise RuntimeError('Isolated API startup failed; inspect private QA log')
            try:
                with await asyncio.to_thread(urllib.request.urlopen, origin + '/health/live', None, 2) as response:
                    if response.status == 200:
                        break
            except (OSError, urllib.error.HTTPError):
                pass
            await asyncio.sleep(.25)
        else:
            raise RuntimeError('Isolated API readiness timed out')
        if enrollment:
            from check_mfa_enrollment import scenario
            report=await scenario(origin,sql,start,fixture,folder)
            (folder/'validation.json').write_text(json.dumps(report,indent=2)+'\n')
            print(json.dumps(report,indent=2))
            return
        if website:
            from check_website_beta import scenario
            report=await scenario(origin,sql,start,fixture,folder)
            (folder/'validation.json').write_text(json.dumps(report,indent=2)+'\n')
            print(json.dumps(report,indent=2))
            return
        clients = {}
        passwords = {}

        def request(client, path, body=None):
            req = urllib.request.Request(origin + path, data=None if body is None else json.dumps(body).encode(), headers={'Content-Type': 'application/json', 'Origin': origin, 'X-Azums-CSRF': '1'})
            try:
                response = client.open(req, timeout=10)
            except urllib.error.HTTPError as error:
                response = error
            with response:
                return response.status, json.loads(response.read())

        for case in ['accepted', 'expired', 'superseded', 'unknown', 'crashed', 'notallowed']:
            client = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(http.cookiejar.CookieJar()))
            clients[case] = client
            passwords[case] = secrets.token_urlsafe(24)
            status, payload = await asyncio.to_thread(request, client, '/v1/auth/register', {'email': f'mail-{case}@getazums.com', 'password': passwords[case], 'display_name': 'Isolated mail fixture'})
            assert status == 201 and payload['delivery_mode'] == 'smtp', case
        await asyncio.to_thread(sql, "UPDATE iam_email_challenges SET expires_at=now()-interval '1 second' WHERE user_id=(SELECT id FROM iam_users WHERE email='mail-expired@getazums.com')")
        await asyncio.to_thread(sql, "UPDATE iam_email_challenges SET token_hash=repeat('f',64) WHERE user_id=(SELECT id FROM iam_users WHERE email='mail-superseded@getazums.com')")
        await asyncio.to_thread(sql, "UPDATE iam_mail_delivery SET state='dispatching',attempts=1,lease_owner='00000000-0000-0000-0000-000000000001',lease_until=now()-interval '1 second' WHERE outbox_id=(SELECT id FROM iam_mail_outbox WHERE recipient='mail-crashed@getazums.com')")
        workers = [start('mailer1', 'mail-worker'), start('mailer2', 'mail-worker')]
        rows = None
        for attempt in range(100):
            if any(worker.poll() is not None for worker in workers):
                raise RuntimeError('TLS fixture mail worker stopped; inspect private QA logs')
            raw = await asyncio.to_thread(sql, "SELECT json_agg(json_build_object('recipient',o.recipient,'state',d.state,'attempts',d.attempts,'code',d.last_code,'accepted',o.delivered_at IS NOT NULL)) FROM iam_mail_delivery d JOIN iam_mail_outbox o ON o.id=d.outbox_id")
            rows = json.loads(raw)
            if len(rows) == 6 and all(row['state'] not in ['queued', 'dispatching'] for row in rows):
                break
            await asyncio.sleep(.25)
        else:
            raise RuntimeError('Outbox transitions did not settle')
        by_case = {row['recipient'].split('@')[0].removeprefix('mail-'): row for row in rows}
        assert by_case['accepted']['state'] == 'accepted' and by_case['accepted']['accepted']
        assert by_case['unknown']['state'] == 'unknown' and not by_case['unknown']['accepted']
        assert by_case['crashed']['state'] == 'unknown' and by_case['crashed']['code'] == 'lease_expired'
        assert all(by_case[case]['state'] == 'expired' for case in ['expired', 'superseded', 'notallowed'])
        assert len(fixture.messages) == 2 and all(message['tls'] for message in fixture.messages)
        assert len({message['id'] for message in fixture.messages}) == 2
        accepted = next(message for message in fixture.messages if message['recipient'] == 'mail-accepted@getazums.com')
        token = re.search(r'(?m)^([a-f0-9]{64})\r?$', accepted['body']).group(1)
        status, _ = await asyncio.to_thread(request, clients['accepted'], '/v1/auth/verify-email', {'token': token})
        assert status == 200
        status, _ = await asyncio.to_thread(request, clients['accepted'], '/v1/auth/verify-email', {'token': token})
        assert status != 200, 'Verification token was reusable'
        status, payload = await asyncio.to_thread(request, clients['accepted'], '/v1/auth/me')
        assert status == 200 and payload['user']['email_verified'] and not payload['user']['mfa_verified']
        status, _ = await asyncio.to_thread(request, clients['accepted'], '/v1/auth/register', {'email': 'mail-accepted@getazums.com', 'password': passwords['accepted'], 'display_name': 'Duplicate'})
        assert status == 409
        await asyncio.sleep(4)
        assert len(fixture.messages) == 2, 'Uncertain submission was retried'
        expected = {int(p.name.split('_', 1)[0]): hashlib.sha384(p.read_bytes()).hexdigest() for p in (ROOT/'migrations').glob('*.sql')}
        actual = await asyncio.to_thread(sql, "SELECT version||':'||encode(checksum,'hex') FROM _sqlx_migrations WHERE success ORDER BY version")
        assert {int(line.split(':')[0]):line.split(':')[1] for line in actual.splitlines()} == expected
        for handle in handles:
            handle.flush()
        output = '\n'.join(file.read_text(encoding='utf-8') for file in folder.glob('*.log'))
        assert smtp_password not in output and token not in output
        report = {'status': 'PASS', 'scope': 'ISOLATED_LOCAL_API_POSTGRES_TLS_SMTP', 'verified_at': datetime.now(timezone.utc).isoformat(), 'checks': ['TLS with explicit fixture CA and authenticated SMTP', 'two concurrent mail workers dispatch each original message once', 'encrypted outbox token accepted by real email-verification handler', 'consumed token cannot verify twice', 'email verification does not bypass MFA', 'expired and superseded challenges produce no SMTP message', 'recipient allowlist prevents unrelated mail', 'lost SMTP acknowledgement remains unknown without retry', 'expired dispatch lease remains unknown without retry', 'duplicate registration cannot create another delivery', 'all current migration versions and SHA384 checksums match fresh isolated database', 'credentials and verification tokens absent from runtime logs'], 'messages_to_real_provider': 0, 'fixture_messages': len(fixture.messages), 'original_database_touched': False, 'real_money_enabled': False, 'container': container}
        (folder / 'validation.json').write_text(json.dumps(report, indent=2) + '\n')
        latest = ROOT / '.local/launch/hosted-mail-qa-latest.json'
        latest.parent.mkdir(parents=True, exist_ok=True)
        latest.write_text(json.dumps({'directory': str(folder), 'container': container, 'report': report}, indent=2) + '\n')
        print(json.dumps(report, indent=2))
    finally:
        for process in processes:
            if process.poll() is None:
                process.terminate()
        for process in processes:
            try:
                process.wait(timeout=10)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()
        for handle in handles:
            handle.close()
        if server:
            server.close()
            try:
                await asyncio.wait_for(server.wait_closed(), 5)
            except asyncio.TimeoutError:
                # Fault-injected TLS disconnects must not indefinitely stall
                # teardown; asyncio.run cancels the remaining fixture handlers.
                pass
        subprocess.run(['docker', 'stop', container], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        # Deliberately retain the isolated database and ignored QA evidence.


if __name__ == '__main__':
    asyncio.run(main(), loop_factory=asyncio.SelectorEventLoop if os.name == 'nt' else None)
