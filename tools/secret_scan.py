"""Small local credential-pattern gate, not a full security assessment."""
from pathlib import Path
import re
import subprocess
import sys

root = Path(__file__).resolve().parents[1]
result = subprocess.run(["git", "ls-files", "--cached", "--others", "--exclude-standard", "-z"], cwd=root, capture_output=True, check=True)
paths = {root / name for name in result.stdout.decode("utf-8").split("\0") if name}
patterns = {
    "private_key": re.compile(r"-----BEGIN (?:RSA |EC |OPENSSH )?PRIVATE KEY-----"),
    "aws_access_key": re.compile(r"\b(?:AKIA|ASIA)[A-Z0-9]{16}\b"),
    "github_token": re.compile(r"\b(?:gh[pousr]_[A-Za-z0-9]{30,}|github_pat_[A-Za-z0-9_]{40,})\b"),
    "paystack_live_key": re.compile(r"\bsk_live_[A-Za-z0-9]{32,}\b"),
    "paystack_test_key": re.compile(r"\b(?:sk|pk)_test_[A-Za-z0-9]{32,}\b"),
    "alchemy_credential_url": re.compile(r"(?:solana-(?:mainnet|devnet)|base-(?:mainnet|sepolia))\.(?:g|streaming)\.alchemy\.com/v2/[A-Za-z0-9_-]{20,128}"),
    "turnkey_private_pkcs8": re.compile(r'"private_key_pkcs8"\s*:\s*"[A-Za-z0-9+/]{90,}={0,2}"'),
    "database_password": re.compile(r"postgres(?:ql)?://[^:\s]+:([^@\s]+)@"),
}
violations = []
for path in sorted(paths):
    if path.suffix.lower() not in {".rs", ".toml", ".yaml", ".yml", ".py", ".md", ".json", ".ts", ".tsx", ".txt", ".js", ".mjs", ".cjs", ".css", ".html"} or not path.is_file():
        continue
    for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        for name, pattern in patterns.items():
            for match in pattern.finditer(line):
                if name == "database_password" and (
                    "{" in match.group(1)
                    or "<" in match.group(1)
                    # A disposable-test URL assembled from a runtime environment
                    # lookup is not a stored credential. Keep literal URLs covered.
                    or "+env[" in match.group(1)
                ):
                    continue
                violations.append(f"{path.relative_to(root).as_posix()}:{number}: {name}")
if violations:
    print("Credential-pattern gate FAILED (values omitted):\n" + "\n".join(violations))
    sys.exit(1)
print(f"Credential-pattern gate PASS: {len(paths)} non-ignored files considered; no matching credentials. Binary artifacts not inspected.")
