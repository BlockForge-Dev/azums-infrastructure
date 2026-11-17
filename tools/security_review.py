"""Build/verify a bounded offline M31 assessor packet from committed source.

Integrity is anchored by an expected SHA-256 supplied outside the packet. This
tool never authenticates an assessor, accepts risk, or authorizes live execution.
"""
from pathlib import Path, PurePosixPath
import argparse
import hashlib
import io
import json
import re
import stat
import subprocess
import tarfile
import zipfile

ROOT = Path(__file__).resolve().parents[1]
FORMAT = 'azums-m31-security-review-v1'
ATTACKS = {'attacker_sweep', 'wrong_token', 'gas_draining', 'signer_bypass', 'double_payout', 'invoice_overcharge'}
PREFIXES = ('apps/', 'crates/', 'migrations/', 'sdk/typescript/', 'infra/', 'tools/', '.github/', 'docs/contracts/', 'docs/v2/m31/')
TOP = {'Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml', 'compose.yaml', '.dockerignore', '.gitattributes', '.gitignore'}
EVIDENCE = ['evidence/v2/m30/release.json', 'evidence/v2/m30/rust-tests.json', 'evidence/v2/m30/engineering-checks.json', 'evidence/v2/m31/attack-checks.json', 'evidence/v2/m31/tool-checks.json']
MAX_BYTES = 128 * 1024 * 1024
MAX_FILE = 16 * 1024 * 1024
MAX_ENTRIES = 1000


class ReviewError(ValueError):
    pass


def require(condition, message):
    if not condition:
        raise ReviewError(message)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def json_bytes(value):
    return (json.dumps(value, sort_keys=True, indent=2, ensure_ascii=False) + '\n').encode()


def read_json(data):
    def pairs(items):
        out = {}
        for key, value in items:
            require(key not in out, 'Duplicate JSON field')
            out[key] = value
        return out
    return json.loads(data, object_pairs_hook=pairs, parse_constant=lambda _: (_ for _ in ()).throw(ReviewError('Non-finite JSON number')))


def safe_name(name):
    require(isinstance(name, str) and name and '\\' not in name and ':' not in name and '\x00' not in name, 'Unsafe packet member')
    p = PurePosixPath(name)
    require(not p.is_absolute() and str(p) == name and all(x not in {'.', '..'} for x in p.parts), 'Unsafe packet path')
    require(all(not x.startswith('.') or x in {'.github', '.dockerignore', '.gitattributes', '.gitignore'} for x in p.parts), 'Private/hidden packet path')
    require(not any(x in {'node_modules', 'target', '__pycache__'} for x in p.parts), 'Build/private packet path')
    require(p.suffix.lower() not in {'.pem', '.key', '.pk8', '.dump', '.env'}, 'Private key/database packet path')
    return name


def source_allowed(name):
    if name not in TOP and not name.startswith(PREFIXES):
        return False
    safe_name(name)
    return True


def git(*args):
    return subprocess.run(['git', *args], cwd=ROOT, capture_output=True, check=True).stdout


def committed_files(commit):
    # communicate() drains stdout/stderr fully, avoiding Windows streaming-tar EOF deadlocks.
    names = git('ls-tree', '-r', '--name-only', '-z', commit).decode('utf-8').split('\0')
    # Select paths in Git before archiving: historical browser recordings and PDFs
    # are intentionally outside this bounded source review packet.
    selected = sorted(n for n in TOP | set(EVIDENCE) if n in names)
    selected += [p.rstrip('/') for p in PREFIXES if any(n.startswith(p) for n in names)]
    raw = git('archive', '--format=tar', commit, '--', *selected)
    require(len(raw) <= MAX_BYTES * 2, 'Source archive too large')
    result = {}
    with tarfile.open(fileobj=io.BytesIO(raw)) as archive:
        for member in archive:
            if not member.isfile():
                require(member.isdir(), 'Source symlinks/special files are unsupported')
                continue
            if source_allowed(member.name) or member.name in EVIDENCE:
                safe_name(member.name)
                require(member.size <= MAX_FILE, 'Source file too large')
                result[member.name] = archive.extractfile(member).read()
    return result


def validate_materials(source, baseline, attacks, plan, findings):
    require(plan['schema_version'] == 1 and plan['milestone'] == 'V2 M31', 'Unknown review plan')
    require(plan['baseline_source_commit'] == baseline['source_commit'], 'Review target source drift')
    require(plan['runtime_image_id'] == baseline['runtime_image_id'], 'Review image drift')
    require(len(plan['acceptance_blockers']) >= 6 and all(x['status'] == 'OPEN' and x['accepted_by'] is None for x in plan['acceptance_blockers']), 'Unverified risk acceptance')
    require(plan['independent_assessor'] is None and plan['signed_report'] is None, 'Independent review has not been verified by this preparation tool')
    require(findings['assessment_status'] == 'NOT_INDEPENDENTLY_ASSESSED', 'Unverified assessment claim')
    require(findings['critical_findings_count'] is None and findings['high_findings_count'] is None, 'Unknown findings are not zero findings')
    require(findings['findings'] == [] and findings['risk_acceptances'] == [], 'External finding/acceptance ingestion requires a separate trusted review')
    require(findings['remediation_commits'] == [], 'No internal remediation was required for this unchanged runtime')
    require(len(plan['scope']) == 3, 'Exact asset lanes required')
    registry = read_json(source['crates/registry/src/manifest.json'])
    assets = {a['asset_id']: a for a in registry['assets']}
    require({x['asset_id'] for x in plan['scope']} == {'USDC_SOL', 'USDT_SOL', 'USDC_BASE'}, 'Unexpected or repeated asset lane')
    for lane in plan['scope']:
        asset = assets[lane['asset_id']]
        for name in ['network_id', 'asset_version', 'token_identifier']:
            require(lane[name] == asset[name], 'Exact registry identity mismatch')
        require(lane['provider_profile'] == 'fixture_strict' and lane['execution_mode'] == 'development_protocol_only', 'Unsupported provider/live claim')
        require(lane['independent_review'] == 'NOT_PERFORMED' and lane['native_execution_tested'] is False, 'Unverified lane certification')
    require(attacks['mode'] == 'internal_loopback_adversarial_fixtures', 'Unexpected attack trust domain')
    require(attacks['reviewed_source_commit'] == baseline['source_commit'] and attacks['runtime_image_id'] == baseline['runtime_image_id'], 'Attack/runtime source mismatch')
    require(attacks['harness_git_text_sha256'] == sha(source['tools/check_v2_m31.py']), 'Attack harness differs from captured run')
    require(set(attacks['required_attack_classes']) == ATTACKS, 'Required attack set incomplete')
    require(ATTACKS <= {x['attack'] for x in attacks['checks']}, 'Missing attack result')
    require(len(attacks['checks']) == 14 and all(x['status'] == 'PASS' for x in attacks['checks']), 'Attack group missing or failed')
    by_attack = {name: [x['observations'] for x in attacks['checks'] if x['attack'] == name] for name in ATTACKS | {'key_boundary'}}
    for name in ['wrong_token', 'signer_bypass', 'double_payout']:
        require(len(by_attack[name]) == 3 and {v['asset'] for v in by_attack[name]} == set(assets), 'Incomplete asset attack coverage')
    require(all(v['dispatch_attempts'] == 0 for name in ['wrong_token', 'signer_bypass'] for v in by_attack[name]), 'Unsafe preapproval dispatch')
    require(all(v['dispatches'] == 1 and v['modeled_chain_records'] == 1 and v['concurrent_signed_http_requests'] == 12 and v['actual_payout_verified'] is False for v in by_attack['double_payout']), 'Duplicate or uncertified effect claim')
    require(len(by_attack['attacker_sweep']) == 1 and by_attack['attacker_sweep'][0]['ownership_networks'] == 2, 'Missing treasury proof coverage')
    proposals = by_attack['attacker_sweep'][0]['source_bound_proposals']
    require(len(proposals) == 3 and {v['asset'] for v in proposals} == set(assets) and all(v['attacker_payouts'] == 0 for v in proposals), 'Unsafe/incomplete sweep result')
    require(len(by_attack['gas_draining']) == 2 and {v['unit'] for v in by_attack['gas_draining']} == {'wei', 'lamports'}, 'Missing fee-chain coverage')
    for v in by_attack['gas_draining']:
        expected_assets = ['USDC_BASE'] if v['unit'] == 'wei' else ['USDC_SOL', 'USDT_SOL']
        require(v['assets'] == expected_assets and v['concurrent_approvals'] == 8 and v['admitted'] == 2 and v['denied'] == 6 and v['reservations'] == 2, 'Unsafe/incomplete fee cap')
        require(v['retained_fee_ceiling_raw'] == ('84000000000000' if v['unit'] == 'wei' else '10000') and v['dispatches_without_customer_signature'] == 0 and v['policy_replacement_refunds_budget'] is False and v['actual_network_spend_verified'] is False, 'Changed gas liability claim')
    require(len(by_attack['invoice_overcharge']) == 1, 'Missing invoice coverage')
    invoice = by_attack['invoice_overcharge'][0]
    require(invoice['repeated_canonical_events'] == 10000 and invoice['extra_usage_inserted'] == 0 and invoice['amount_overrides_rejected'] == 3 and invoice['oversized_credit_denied'] is True and invoice['exact_minor_units_recomputed'] is True and invoice['journals_balanced'] is True and invoice['customer_principal_used'] is False, 'Unsafe invoice result')
    require(len(by_attack['key_boundary']) == 1 and by_attack['key_boundary'][0]['non_signer_mounts_checked'] == 10, 'Missing key mount coverage')
    for flag in ['independent_security_review', 'signed_external_report', 'actual_chain_execution', 'full_m31_done', 'production_enabled']:
        require(attacks[flag] is False, 'Internal evidence cannot become independent or live evidence')
    baseline_bytes = source['evidence/v2/m30/release.json']
    # Source Git text is LF; a Windows evidence capture may bind its CRLF checkout.
    require(attacks['baseline_release_sha256'] in {sha(baseline_bytes), sha(baseline_bytes.replace(b'\r\n', b'\n').replace(b'\n', b'\r\n'))}, 'Baseline evidence commitment mismatch')
    for name, checksum in baseline['source_git_blob_sha256'].items():
        if name in baseline['runtime_source_raw_sha256']:
            require(name in source and sha(source[name]) == checksum, 'Reviewed runtime source changed; recertify exact source')
    require(len(baseline['runtime_source_raw_sha256']) == 155, 'Unexpected runtime source/recipe set')
    rust = read_json(source['evidence/v2/m30/rust-tests.json'])
    require(rust['unit_tests_observed_passed'] == 84 and len(rust['test_image_source_raw_sha256']) == 153, 'Unexpected inherited Rust/source evidence')
    require(all(baseline['runtime_source_raw_sha256'].get(name) == digest for name, digest in rust['test_image_source_raw_sha256'].items()), 'Runtime/test input mismatch')
    require(baseline['full_m30_done'] is False and baseline['production_enabled'] is False, 'Baseline certification scope changed')
    tools = read_json(source['evidence/v2/m31/tool-checks.json'])
    require(tools['status'] == 'PASS' and tools['tests'] == 24 and tools['independent_review'] is False, 'Tool validation evidence missing')
    require(tools['tool_git_text_sha256'] == {name: sha(source[name]) for name in ['tools/security_review.py', 'tools/check_v2_m31_review.py']}, 'Stale tool validation evidence')


def gate(plan):
    return {'integrity_scope': 'caller-anchored artifact integrity only', 'independent_identity_verified': False, 'signed_report_verified': False, 'critical_findings_evaluated': False, 'high_risks_formally_accepted': False, 'live_authorization': False, 'full_m31_done': False, 'blockers': [b['id'] for b in plan['acceptance_blockers']], 'required_external_evidence': ['Independent signed report naming tested chain/asset/provider/source/image', 'Assessor identity and signing-key verification outside this packet', 'Critical finding remediation and assessor retest', 'High-risk treatment and explicit authorized acceptance', 'Native end-to-end attack evidence for every proposed live combination']}


def build(commit, output):
    require(bool(re.fullmatch(r'[0-9a-f]{40}', commit)), 'Supply a full committed source SHA')
    source = committed_files(commit)
    for name in EVIDENCE + ['docs/v2/m31/review-target.json', 'docs/v2/m31/findings.json']:
        require(name in source, 'Missing committed review input: ' + name)
    baseline = read_json(source[EVIDENCE[0]])
    attacks = read_json(source['evidence/v2/m31/attack-checks.json'])
    plan = read_json(source['docs/v2/m31/review-target.json'])
    findings = read_json(source['docs/v2/m31/findings.json'])
    validate_materials(source, baseline, attacks, plan, findings)
    files = {'source/' + name: data for name, data in source.items() if source_allowed(name)}
    files.update({name: source[name] for name in EVIDENCE})
    manifest = {'format': FORMAT, 'packet_source_commit': commit, 'reviewed_runtime_source_commit': baseline['source_commit'], 'runtime_image_id': baseline['runtime_image_id'], 'files': {name: {'sha256': sha(data), 'bytes': len(data)} for name, data in sorted(files.items())}, 'gate': gate(plan)}
    files['manifest.json'] = json_bytes(manifest)
    require(len(files) <= MAX_ENTRIES and sum(map(len, files.values())) <= MAX_BYTES, 'Packet exceeds bounds')
    require(output.parent.is_dir() and not output.exists(), 'Output directory must exist and output must be new')
    output = output.resolve()
    require(output.is_relative_to(ROOT) and not output.is_relative_to(ROOT / '.git'), 'Output must stay within workspace outside Git metadata')
    with zipfile.ZipFile(output, 'x', compression=zipfile.ZIP_DEFLATED, compresslevel=9) as archive:
        for name, data in sorted(files.items()):
            info = zipfile.ZipInfo(safe_name(name), (2026, 11, 17, 0, 0, 0))
            info.create_system = 0
            info.compress_type = zipfile.ZIP_DEFLATED
            info.external_attr = 0o100644 << 16
            archive.writestr(info, data)
    return verify(output, sha(output.read_bytes()))


def verify(path, expected):
    require(bool(re.fullmatch(r'[0-9a-f]{64}', expected)), 'Expected SHA-256 is required from a trusted separate channel')
    require(path.stat().st_size <= MAX_BYTES, 'Compressed packet too large')
    raw = path.read_bytes()
    require(sha(raw) == expected, 'Packet SHA-256 mismatch')
    files = {}
    with zipfile.ZipFile(io.BytesIO(raw)) as archive:
        entries = archive.infolist()
        require(len(entries) <= MAX_ENTRIES and sum(x.file_size for x in entries) <= MAX_BYTES, 'Packet exceeds decompression bounds')
        folded = set()
        for item in entries:
            name = safe_name(item.filename)
            require(name not in files and name.casefold() not in folded, 'Duplicate/case-colliding member')
            folded.add(name.casefold())
            mode = item.external_attr >> 16
            require(not item.is_dir() and not stat.S_ISLNK(mode) and stat.S_IFMT(mode) in {0, stat.S_IFREG}, 'Packet special file')
            require(item.file_size <= MAX_FILE and item.compress_type in {zipfile.ZIP_STORED, zipfile.ZIP_DEFLATED} and not item.flag_bits & 1, 'Unsupported or oversized member')
            files[name] = archive.read(item)
    require('manifest.json' in files, 'Missing manifest')
    manifest = read_json(files.pop('manifest.json'))
    require(manifest['format'] == FORMAT and bool(re.fullmatch(r'[0-9a-f]{40}', manifest['packet_source_commit'])), 'Unknown manifest/source')
    require(set(files) == set(manifest['files']), 'Missing or extra manifest member')
    for name, data in files.items():
        require(manifest['files'][name] == {'sha256': sha(data), 'bytes': len(data)}, 'Member digest/size mismatch')
        require(name in EVIDENCE or name.startswith('source/') and source_allowed(name[7:]), 'Non-allowlisted member')
    source = {name[7:]: data for name, data in files.items() if name.startswith('source/')}
    source.update({name: files[name] for name in EVIDENCE})
    plan = read_json(source['docs/v2/m31/review-target.json'])
    baseline = read_json(source[EVIDENCE[0]])
    validate_materials(source, baseline, read_json(source['evidence/v2/m31/attack-checks.json']), plan, read_json(source['docs/v2/m31/findings.json']))
    require(manifest['reviewed_runtime_source_commit'] == baseline['source_commit'] and manifest['runtime_image_id'] == baseline['runtime_image_id'], 'Manifest target drift')
    require(manifest['gate'] == gate(plan), 'Altered assessment/authorization claim')
    return {'status': 'INTEGRITY_VERIFIED_CERTIFICATION_OPEN', 'packet_sha256': expected, 'packet_source_commit': manifest['packet_source_commit'], 'reviewed_runtime_source_commit': baseline['source_commit'], 'files': len(files), 'attack_groups': 14, **gate(plan)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest='command', required=True)
    b = commands.add_parser('build')
    b.add_argument('--source', required=True)
    b.add_argument('--output', required=True, type=Path)
    v = commands.add_parser('verify')
    v.add_argument('packet', type=Path)
    v.add_argument('--expected-sha256', required=True)
    args = parser.parse_args()
    try:
        result = build(args.source, args.output) if args.command == 'build' else verify(args.packet, args.expected_sha256)
    except (ReviewError, KeyError, TypeError, ValueError, OSError, zipfile.BadZipFile, subprocess.CalledProcessError):
        parser.exit(1, 'Review packet check failed; untrusted/private values omitted.\n')
    print(json.dumps(result, indent=2))


if __name__ == '__main__':
    main()
