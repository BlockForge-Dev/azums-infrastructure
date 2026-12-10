"""Run precompiled wallet-scale tests against owned local PostgreSQL17 only.

Inert without --execute. Never compiles, contacts a real provider, uses a hosted
database or changes deployment state. Each selected test gets a fresh database.
Logs, source hashes and receipts remain after the owned fixture data is removed.
"""
import argparse
import datetime
import hashlib
import json
import os
from pathlib import Path
import re
import secrets
import shutil
import socket
import subprocess
import time
import uuid

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_TESTS = ("api", "observer-safety", "observer-scale", "worker")
COMMERCIAL_TEST = "paystack::integration_tests::verified_purchase_is_tenant_bound_exact_atomic_and_idempotent"
TESTS = {
    "api": (
        "azums_wallet_scale_api_qa",
        "wallet_provisioning::tests::scoped_api_batches_and_holder_proofs_are_durable_and_idempotent",
    ),
    "observer-safety": (
        "azums_native_observer_qa",
        "native_observer::tests::durable_polling_isolates_failures_and_fences_expired_workers",
    ),
    "observer-scale": (
        "azums_native_observer_scale_qa",
        "native_observer::tests::bounded_scale_batches_drain_both_networks_without_duplicate_evidence",
    ),
    "worker": (
        "azums_commercial_qa",
        COMMERCIAL_TEST,
    ),
    "commercial": ("azums_wallet_plan_qa", COMMERCIAL_TEST),
}


def sha(path):
    with path.open("rb") as stream:
        digest = hashlib.file_digest(stream, "sha256")
    return digest.hexdigest()


def write(path, value):
    with path.open("x", encoding="utf-8") as stream:
        json.dump(value, stream, indent=2)
        stream.write("\n")


def source_inputs():
    paths = [ROOT / name for name in ("Cargo.toml", "Cargo.lock", "rust-toolchain.toml")]
    for root in (ROOT / "crates", ROOT / "apps"):
        for package in root.iterdir():
            if package.is_dir():
                paths.extend((package / "src").rglob("*.rs"))
                if (package / "Cargo.toml").is_file():
                    paths.append(package / "Cargo.toml")
    paths.extend((ROOT / "migrations").glob("*.sql"))
    paths.extend((ROOT / "infra/rsg02").glob("*.sql"))
    return {p.relative_to(ROOT).as_posix(): sha(p) for p in sorted(set(paths)) if p.is_file()}


def clean_environment():
    # An allowlist excludes every inherited AZUMS, RPC, signing, billing, API,
    # proxy and PostgreSQL setting, including real provider credentials.
    allowed = {
        "SYSTEMROOT", "WINDIR", "TEMP", "TMP", "COMSPEC", "PATHEXT", "PATH",
        "LOCALAPPDATA", "APPDATA", "USERPROFILE", "PROGRAMFILES", "PROGRAMFILES(X86)",
    }
    env = {key: value for key, value in os.environ.items() if key.upper() in allowed}
    env.update(PGCONNECT_TIMEOUT="2", PGCLIENTENCODING="UTF8", RUST_BACKTRACE="1",
               RUST_MIN_STACK="33554432", CARGO_NET_OFFLINE="true", PYTHONUTF8="1")
    return env


def run(args):
    binary = args.test_binary.resolve()
    if not binary.is_file() or not binary.is_relative_to(ROOT) or binary.suffix.lower() != ".exe":
        raise ValueError("An existing workspace-local Windows Rust test executable is required")
    selected = [name for name in TESTS if name in (args.only or DEFAULT_TESTS)]
    output_root = args.output_root.resolve()
    if not output_root.is_relative_to((ROOT / ".local").resolve()):
        raise ValueError("Evidence output must be inside the workspace .local directory")
    if not 10 <= args.test_timeout <= 1800:
        raise ValueError("Per-test deadline must be 10..1800 seconds")
    if shutil.disk_usage(ROOT).free < 512 * 2**20:
        raise ValueError("At least512MiB free storage is required for disposable PostgreSQL")
    folder = output_root / (datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%dT%H%M%SZ") + "-" + uuid.uuid4().hex[:10])
    folder.mkdir(parents=True)
    env = clean_environment()
    if os.name == "nt":
        owner = subprocess.check_output(["whoami"], env=env, text=True, timeout=10).strip()
        subprocess.run(["icacls", str(folder), "/inheritance:r", "/grant:r",
                        owner + ":(OI)(CI)F", "SYSTEM:(OI)(CI)F"], env=env,
                       check=True, capture_output=True, timeout=20)
    marker = {"owner": "check_wallet_scale_rust.py", "nonce": uuid.uuid4().hex,
              "data": str((folder / "postgres-data").resolve()), "selected": selected}
    write(folder / "owned-fixture.json", marker)
    pg = args.pg_bin.resolve() if args.pg_bin else Path(shutil.which("postgres", path=env.get("PATH")) or "").parent
    for name in ("postgres.exe", "initdb.exe", "psql.exe", "pg_isready.exe", "createdb.exe", "pg_ctl.exe"):
        if not (pg / name).is_file():
            raise ValueError("Installed native PostgreSQL17 tools are required")
    manifest = source_inputs()
    write(folder / "source-hashes.json", manifest)
    binary_sha = sha(binary)
    started = time.monotonic()
    data = folder / "postgres-data"
    password_file = folder / "fixture-password"
    passfile = folder / "fixture-pgpass"
    process = None
    output = None
    cleanup_code = None
    data_removed = False
    error_type = None
    stages = []
    admin = "wallet_scale_fixture"
    def command(values, **kwargs):
        return subprocess.run(values, env=env, cwd=folder, capture_output=True, check=True,
                              timeout=kwargs.pop("timeout", 60), **kwargs)
    try:
        version = command([str(pg / "psql.exe"), "--version"]).stdout.decode()
        if "PostgreSQL) 17." not in version:
            raise ValueError("Native PostgreSQL17 required")
        available = command([str(binary), "--list", "--format", "terse"]).stdout.decode()
        (folder / "binary-tests.txt").write_text(available, encoding="utf-8")
        for name in selected:
            if not re.search(r"^" + re.escape(TESTS[name][1]) + r": test$", available, re.MULTILINE):
                raise ValueError("Compiled test executable does not contain the selected exact test")
        password = secrets.token_hex(32)
        password_file.write_text(password, encoding="utf-8")
        init = command([str(pg / "initdb.exe"), "-D", str(data), "-U", admin,
                        "--auth-local=scram-sha-256", "--auth-host=scram-sha-256",
                        "--pwfile=" + str(password_file), "--no-locale", "--encoding=UTF8", "--no-instructions"])
        (folder / "initdb.log").write_bytes(init.stdout + init.stderr)
        with socket.socket() as sock:
            sock.bind(("127.0.0.1", 0))
            port = sock.getsockname()[1]
        passfile.write_text(f"127.0.0.1:{port}:*:{admin}:{password}\n", encoding="utf-8")
        env["PGPASSFILE"] = str(passfile)
        output = (folder / "postgres.log").open("wb")
        process = subprocess.Popen(
            [str(pg / "postgres.exe"), "-D", str(data), "-h", "127.0.0.1", "-p", str(port),
             "-c", "max_connections=24", "-c", "shared_buffers=32MB", "-c", "work_mem=2MB",
             "-c", "max_wal_size=64MB", "-c", "min_wal_size=32MB", "-c", "temp_file_limit=65536"],
            env=env, cwd=folder, stdin=subprocess.DEVNULL, stdout=output, stderr=subprocess.STDOUT,
            creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
        )
        for _ in range(100):
            if process.poll() is not None:
                raise RuntimeError("Owned local PostgreSQL exited during startup")
            ready = subprocess.run([str(pg / "pg_isready.exe"), "-h", "127.0.0.1", "-p", str(port),
                                    "-U", admin, "-d", "postgres"], env=env, capture_output=True, timeout=3)
            if ready.returncode == 0:
                break
            time.sleep(.2)
        else:
            raise TimeoutError("Owned PostgreSQL startup deadline")
        for name in selected:
            database, test = TESTS[name]
            command([str(pg / "createdb.exe"), "-h", "127.0.0.1", "-p", str(port), "-U", admin, database])
            stage_folder = folder / name
            stage_folder.mkdir()
            child_env = dict(env)
            child_env.update(AZUMS_TEST_DATABASE_URL=f"postgres://{admin}:{password}@127.0.0.1:{port}/{database}")
            if name == "api":
                child_env.update(AZUMS_NATIVE_WALLETS_ENABLED="true",
                                 AZUMS_BROWSER_WALLET_KEYS_ENABLED="true",
                                 AZUMS_WALLET_SCALE_ENABLED="true")
            if name == "commercial":
                child_env["AZUMS_TEST_WALLET_PLAN_ONLY"] = "true"
            if name == "worker":
                # The existing test creates its provisioner URL without an inline
                # password. Seed only the disposable cluster's role and let
                # SQLx pick up its distinct SCRAM credential from the passfile.
                role = "azums_staging_wallet_provisioner"
                provisioner_password = secrets.token_hex(32)
                command([str(pg / "psql.exe"), "-X", "-q", "-v", "ON_ERROR_STOP=1",
                         "-h", "127.0.0.1", "-p", str(port), "-U", admin, "-d", database],
                        input=("CREATE ROLE " + role + " LOGIN NOSUPERUSER NOCREATEDB "
                               "NOCREATEROLE NOINHERIT NOREPLICATION NOBYPASSRLS "
                               "CONNECTION LIMIT 2 PASSWORD '" + provisioner_password + "';").encode())
                with passfile.open("a", encoding="utf-8") as stream:
                    stream.write(f"127.0.0.1:{port}:{database}:{role}:{provisioner_password}\n")
                child_env.update(AZUMS_TEST_LOCAL_FUNDED_ONLY="true", AZUMS_TEST_DATABASE_AUTHORITY="restricted",
                                 AZUMS_TEST_WALLET_SCALE_ONLY="true", AZUMS_TEST_BROWSER_PROVISIONER="true",
                                 AZUMS_NATIVE_WALLETS_ENABLED="true", AZUMS_NATIVE_TRANSFER_DISPATCH_ENABLED="false",
                                 AZUMS_TEST_NATIVE_CONTRACT_EVIDENCE=str(stage_folder / "native-responses.json"))
            args_test = [str(binary), test, "--ignored", "--exact", "--nocapture", "--test-threads=1"]
            begin = time.monotonic()
            timeout = False
            with (stage_folder / "rust.log").open("wb") as log:
                test_process = subprocess.Popen(args_test, env=child_env, cwd=ROOT, stdout=log,
                                                stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL)
                try:
                    exit_code = test_process.wait(timeout=args.test_timeout)
                except subprocess.TimeoutExpired:
                    timeout = True
                    # This exact owned Rust test executable launches no process
                    # children; the PostgreSQL server is stopped separately.
                    test_process.terminate()
                    test_process.wait(timeout=15)
                    exit_code = 124
            log_text = (stage_folder / "rust.log").read_text(encoding="utf-8", errors="replace")
            passed = exit_code == 0 and re.search(r"test result: ok\. 1 passed; 0 failed; 0 ignored;", log_text) is not None
            proof = stage_folder / "wallet-scale-provider-emulator.json"
            observer_measurements = []
            proof_valid = None
            if name == "worker":
                proof_valid = False
                if proof.is_file():
                    record = json.loads(proof.read_text(encoding="utf-8"))
                    proof_valid = (
                        record.get("status") == "PASS_LOCAL_TWO_HOLDER_SCALE_API_AND_PROVIDER_EMULATOR"
                        and record.get("same_workspace_wallets") == 2 and record.get("accounts") == 4
                        and record.get("real_provider_requests") == 0 and record.get("real_funds_used") is False
                        and record.get("platform_customer_signing_denied") is True
                        and record.get("original_after_commit_timeout_reconciled") is True
                        and record.get("duplicate_job_dispatches_refused") is True
                    )
                passed = passed and proof_valid
            if name == "observer-scale":
                for line in log_text.splitlines():
                    # libtest can prefix its first uncaptured line with the test name.
                    start = line.find("{")
                    if start < 0:
                        continue
                    try:
                        value = json.loads(line[start:])
                    except ValueError:
                        continue
                    if isinstance(value, dict) and value.get("scope") == "ISOLATED_POSTGRES_OBSERVER_QUEUE_ONLY":
                        observer_measurements.append(value)
                passed = passed and sorted(x.get("wallets") for x in observer_measurements) == [100, 500, 1000]
                passed = passed and all(
                    x.get("network_accounts") == x.get("wallets", -1) * 2
                    and x.get("observed") == x.get("network_accounts") == x.get("attempted")
                    and x.get("due_backlog") == x.get("duplicate_observations") == x.get("provider_requests") == 0
                    and x.get("production_freshness_certified") is False
                    for x in observer_measurements
                )
            stage = {"stage": name, "database": database, "test": test, "exit_code": exit_code,
                     "status": "PASS" if passed else "FAIL", "timed_out": timeout,
                     "seconds": round(time.monotonic() - begin, 3), "log": (stage_folder / "rust.log").relative_to(ROOT).as_posix(),
                     "log_sha256": sha(stage_folder / "rust.log"), "real_provider_requests": 0}
            if proof.is_file():
                stage.update(provider_emulator_receipt=proof.relative_to(ROOT).as_posix(), provider_emulator_receipt_sha256=sha(proof),
                             provider_emulator_receipt_valid=proof_valid)
            if observer_measurements:
                stage["isolated_observer_measurements"] = observer_measurements
            stages.append(stage)
            write(stage_folder / "result.json", stage)
            print(json.dumps(stage), flush=True)
            if not passed:
                raise RuntimeError("Selected isolated Rust test failed; preserve original evidence")
    except Exception as error:
        error_type = type(error).__name__
    finally:
        if process is not None:
            if process.poll() is None:
                try:
                    stopped = subprocess.run([str(pg / "pg_ctl.exe"), "-D", str(data), "stop", "-m", "fast", "-w", "-t", "15"],
                                             env=env, capture_output=True, timeout=20)
                    cleanup_code = stopped.returncode
                    process.wait(timeout=10)
                except (subprocess.TimeoutExpired, OSError):
                    cleanup_code = -1
            else:
                cleanup_code = process.returncode
        else:
            cleanup_code = 0
        if output is not None:
            output.close()
        # Verify the exact absolute owned path before recursive deletion, and
        # never delete a running or incompletely stopped database.
        if (process is None or process.poll() is not None) and cleanup_code == 0 and data.exists():
            current_marker = json.loads((folder / "owned-fixture.json").read_text())
            if (current_marker == marker and data.resolve().parent == folder.resolve()
                    and data.name == "postgres-data" and not data.is_symlink()
                    and folder.resolve().is_relative_to(output_root)):
                try:
                    shutil.rmtree(data)
                    data_removed = True
                except OSError:
                    cleanup_code = -2
                    error_type = error_type or "OwnedFixtureCleanupError"
        for temporary_secret in (password_file, passfile):
            try:
                temporary_secret.unlink(missing_ok=True)
            except OSError:
                cleanup_code = -3
                error_type = error_type or "OwnedFixtureSecretCleanupError"
        unchanged = source_inputs() == manifest and sha(binary) == binary_sha
        status = "PASS_LOCAL_WALLET_SCALE_RUST_SUBSET" if (
            error_type is None and len(stages) == len(selected) and all(s["status"] == "PASS" for s in stages)
            and cleanup_code == 0 and data_removed and unchanged
        ) else "FAIL_LOCAL_WALLET_SCALE_RUST_SUBSET"
        receipt = {"status": status, "selected": selected, "stages": stages, "error_type": error_type,
                   "test_binary": binary.relative_to(ROOT).as_posix(), "test_binary_sha256": binary_sha,
                   "source_manifest_sha256": sha(folder / "source-hashes.json"), "source_and_binary_unchanged": unchanged,
                   "runner_sha256": sha(Path(__file__)), "elapsed_seconds": round(time.monotonic() - started, 3),
                   "loopback_only": True, "scrubbed_provider_environment": True, "compilation_performed": False,
                   "real_provider_requests": 0, "vps_sessions": 0, "deployment_or_push": False,
                   "cleanup_exit_code": cleanup_code, "owned_fixture_data_removed": data_removed,
                   "limitation": "Current source and precompiled binary hashes are recorded separately. Parent build evidence must bind that executable to the compiled source. Injected provider behavior and observation completions are local fixtures, not real-provider or production-capacity acceptance."}
        write(folder / "result.json", receipt)
        print(json.dumps({"status": status, "folder": folder.relative_to(ROOT).as_posix(), "stages": len(stages)}), flush=True)
    return 0 if status.startswith("PASS_") else 1


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--execute", action="store_true")
    parser.add_argument("--test-binary", type=Path)
    parser.add_argument("--only", nargs="+", choices=list(TESTS))
    parser.add_argument("--output-root", type=Path, default=ROOT / ".local/wallet-scale-rust")
    parser.add_argument("--pg-bin", type=Path)
    parser.add_argument("--test-timeout", type=int, default=900)
    args = parser.parse_args()
    if not args.execute:
        print(json.dumps({"status": "INERT_LOCAL_WALLET_SCALE_RUST_RUNNER", "stages": list(TESTS),
                          "compilation_performed": False, "real_provider_requests": 0}))
        return 0
    if args.test_binary is None:
        parser.error("--test-binary is required; this runner never compiles")
    return run(args)


if __name__ == "__main__":
    raise SystemExit(main())
