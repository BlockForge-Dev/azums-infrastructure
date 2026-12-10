"""Build a credential-free website-only Hostinger release. Does not deploy or touch Rust.

Example: python tools/prepare_public_website.py --domain YOUR_DOMAIN --contact-email YOUR_ZOHO_ADDRESS
The --preview flag permits example.test inputs for local QA; previews are not deployable.
"""
from pathlib import Path
from datetime import datetime, timezone
import argparse
import hashlib
import ipaddress
import json
import os
import re
import shutil
import subprocess
import uuid
import zipfile

ROOT = Path(__file__).resolve().parents[1]


def validate_settings(domain, contact, preview=False):
    if len(domain) > 253 or not re.fullmatch(r'[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?(?:\.[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?)+', domain):
        raise ValueError('Use the exact lowercase domain without a scheme, port or path')
    try:
        ipaddress.ip_address(domain)
        raise ValueError('A domain name is required, not an IP address')
    except ValueError as error:
        if str(error).startswith('A domain name'):
            raise
    if not preview and (domain.endswith(('.test', '.invalid', '.example', '.localhost')) or domain in {'example.com', 'example.net', 'example.org'}):
        raise ValueError('A real owned domain is required for deployment')
    if len(contact) > 254 or not re.fullmatch(r"[A-Za-z0-9.!#$%&'*+/=?^_`{|}~-]+@" + re.escape(domain), contact):
        raise ValueError('Use an actual Zoho mailbox or alias on this domain')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--domain', required=True)
    parser.add_argument('--contact-email', required=True)
    parser.add_argument('--preview', action='store_true')
    parser.add_argument('--sandbox-url', default='', help='Optional already verified HTTPS sandbox sign-in URL')
    args = parser.parse_args()
    validate_settings(args.domain, args.contact_email, args.preview)
    if args.sandbox_url and args.sandbox_url != 'https://app.' + args.domain + '/app':
        raise ValueError('Sandbox link must be the exact owned HTTPS application URL')
    release = 'website_' + datetime.now(timezone.utc).strftime('%Y%m%dT%H%M%SZ') + '_' + uuid.uuid4().hex[:8]
    folder = ROOT/'.local/website-builds'/release
    folder.mkdir(parents=True, exist_ok=False)
    output = folder/'output'
    # Explicit allowlist: backend, Cloudflare, Zoho and signing credentials never enter Vite.
    allowed = {'PATH','SYSTEMROOT','WINDIR','TEMP','TMP','COMSPEC','PATHEXT','LOCALAPPDATA','APPDATA','USERPROFILE'}
    env = {k:v for k,v in os.environ.items() if k.upper() in allowed}
    env.update(CI='true', AZUMS_WEB_OUTPUT_DIR=str(output), VITE_AZUMS_WEBSITE_ONLY='true', VITE_AZUMS_PILOT_EMAIL=args.contact_email)
    if args.sandbox_url:
        env['VITE_AZUMS_SANDBOX_URL'] = args.sandbox_url
    app = ROOT/'apps/web'
    with (folder/'build.log').open('w', encoding='utf-8') as log:
        result = subprocess.run(['node', str(app/'node_modules/vite/bin/vite.js'), 'build'], cwd=app, env=env, stdout=log, stderr=log)
    if result.returncode or not (output/'server/index.mjs').is_file():
        raise RuntimeError('Website build failed; see the isolated website build log')
    public = output/'public'
    public.mkdir(exist_ok=True)
    shutil.copyfile(ROOT/'docs/contracts/real-service.openapi.json', public/'openapi.json')
    (public/'sdk').mkdir(exist_ok=True)
    shutil.copyfile(ROOT/'sdk/typescript/azums-sdk.zip', public/'sdk/azums-sdk.zip')
    package = folder/'release'
    package.mkdir()
    shutil.copytree(output, package/'output')
    (package/'tools').mkdir()
    for name in ['website-server.mjs', 'frontend-html-policy.mjs']:
        shutil.copyfile(ROOT/'tools'/name, package/'tools'/name)
    for name in ['Dockerfile', 'compose.yaml', 'Caddyfile']:
        shutil.copyfile(ROOT/'infra/website'/name, package/name)
    image = 'azums-website:' + release.lower()
    (package/'.env').write_text(f'AZUMS_DOMAIN={args.domain}\nAZUMS_ACME_EMAIL={args.contact_email}\nAZUMS_WEBSITE_IMAGE={image}\n', encoding='utf-8')
    manifest = {p.relative_to(package).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted(package.rglob('*')) if p.is_file()}
    report = {'release': release, 'preview_only': args.preview, 'domain': args.domain, 'contact_email': args.contact_email, 'sandbox_url': args.sandbox_url, 'deployed': False, 'financial_api_exposed': False, 'files_sha256': manifest}
    (package/'release.json').write_text(json.dumps(report, indent=2)+'\n', encoding='utf-8')
    if args.preview:
        (package/'PREVIEW_ONLY_DO_NOT_DEPLOY').write_text('Local QA with example-domain contact details. Build a real owned-domain release before deployment.\n')
    archive = folder/(release+'.zip')
    with zipfile.ZipFile(archive, 'x', zipfile.ZIP_DEFLATED) as z:
        for file in sorted(package.rglob('*')):
            if file.is_file():
                z.write(file, file.relative_to(package).as_posix())
    state = {'directory': str(folder), 'package': str(package), 'archive': str(archive), 'preview_only': args.preview, 'deployed': False}
    (ROOT/'.local/public-website-latest.json').write_text(json.dumps(state, indent=2)+'\n')
    print('Website-only release prepared: '+str(archive.relative_to(ROOT)))
    print('Preview only; not deployable.' if args.preview else 'Not deployed. Inspect the release and configure the confirmed VPS/domain before publishing.')


if __name__ == '__main__':
    main()
