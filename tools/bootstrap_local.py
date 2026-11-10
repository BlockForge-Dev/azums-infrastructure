"""Generate local-only secrets. Never overwrite existing credentials or print them."""
from pathlib import Path
import secrets

root = Path(__file__).resolve().parents[1]
folder = root / ".local" / "secrets"
folder.mkdir(parents=True, exist_ok=True)
# Private host directory; individual files must be readable by the non-root
# container UID when Compose implements file secrets as bind mounts.
folder.chmod(0o700)

def write_once(name, value):
    path = folder / name
    if not path.exists():
        path.write_text(value, encoding="utf-8")
    path.chmod(0o444)
    return path.read_text(encoding="utf-8").strip()

password = write_once("postgres_password", secrets.token_hex(32))
write_once("sandbox_token", secrets.token_hex(32))
write_once("identity_key", secrets.token_hex(32))
write_once("database_url", f"postgres://azums_local:{password}@postgres:5432/azums_local")
write_once("database_url_host", f"postgres://azums_local:{password}@127.0.0.1:55432/azums_local")
print("Local credentials prepared under ignored .local/secrets. Values not printed. Production credentials are not used.")
