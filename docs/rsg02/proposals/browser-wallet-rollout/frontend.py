"""Prepare and verify a local-only Lovable image; inert without --execute.

The existing installed Windows dependency cache is reused only after frozen
package/lock equality and direct-package version checks. This is not a fresh
lockfile installation or verification of every installed transitive file.
No dependency installation, pull, registry push, VPS call or deployment exists.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tarfile
import time
import uuid

from common import ROOT, verify

HERE = Path(__file__).resolve().parent
NODE = "node:24.10.0-bookworm-slim@sha256:b8d2197aff9129d16c801a3e3e1b2a873c4946480f5a310f38056df2268c38d9"
RESERVE = int(3.5 * 2**30)
DOCKER_CONTEXT = None
LOCAL_DOCKER_HOSTS = {"npipe:////./pipe/dockerDesktopLinuxEngine", "npipe:////./pipe/docker_engine", "unix:///var/run/docker.sock"}
SECRET_PATTERNS = [
    re.compile(r"-----BEGIN (?:RSA |EC |OPENSSH )?PRIVATE KEY-----"),
    re.compile(r"\bsk_(?:live|test)_[A-Za-z0-9]{32,}\b"),
    re.compile(r"(?:solana-(?:mainnet|devnet)|base-(?:mainnet|sepolia))\.(?:g|streaming)\.alchemy\.com/v2/[A-Za-z0-9_-]{20,128}"),
    re.compile(r'"private_key_pkcs8"\s*:\s*"[A-Za-z0-9+/]{90,}={0,2}"'),
]


def sha(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as source:
        for block in iter(lambda: source.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def write(path: Path, value: dict) -> None:
    with path.open("x", encoding="utf-8") as output:
        json.dump(value, output, indent=2)
        output.write("\n")


def jsonc(raw: str) -> dict:
    """Bun's text lock has JSON trailing commas; never rewrite quoted strings."""
    result = []
    quoted = escaped = False
    for index, char in enumerate(raw):
        if quoted:
            result.append(char)
            if escaped:
                escaped = False
            elif char == "\\":
                escaped = True
            elif char == '"':
                quoted = False
            continue
        if char == '"':
            quoted = True
        if char == "," and raw[index + 1:].lstrip().startswith(("}", "]")):
            continue
        result.append(char)
    return json.loads("".join(result))


def dependency_cache(source: Path) -> dict:
    web = source / "apps/web"
    installed = ROOT / "apps/web"
    for name in ["package.json", "bun.lock"]:
        if sha(web / name) != sha(installed / name):
            raise ValueError("Installed dependency cache belongs to another package/lock revision")
    package = json.loads((web / "package.json").read_text(encoding="utf-8"))
    lock = jsonc((web / "bun.lock").read_text(encoding="utf-8"))
    versions = {}
    for name in sorted(set(package.get("dependencies", {})) | set(package.get("devDependencies", {}))):
        if not re.fullmatch(r"(?:@[A-Za-z0-9_.-]+/)?[A-Za-z0-9_.-]+", name):
            raise ValueError("Unexpected package path")
        manifest = installed / "node_modules" / name / "package.json"
        actual = json.loads(manifest.read_text(encoding="utf-8"))
        recorded = lock.get("packages", {}).get(name)
        if not recorded or actual.get("version") != recorded[0].rsplit("@", 1)[1]:
            raise ValueError("Installed direct package differs from the frozen Bun lock: " + name)
        versions[name] = {"version": actual["version"], "package_json_sha256": sha(manifest)}
    return {"package_json_sha256": sha(web / "package.json"), "bun_lock_sha256": sha(web / "bun.lock"),
            "direct_packages": versions, "fresh_install": False, "transitive_file_integrity_certified": False}


def clean_environment() -> dict:
    allowed = {"PATH", "SYSTEMROOT", "WINDIR", "COMSPEC", "PATHEXT", "TEMP", "TMP",
               "USERPROFILE", "APPDATA", "LOCALAPPDATA", "PROGRAMFILES", "PROGRAMFILES(X86)", "PROGRAMDATA"}
    value = {key: item for key, item in os.environ.items() if key.upper() in allowed}
    value.update(CI="true", NODE_ENV="production", NODE_OPTIONS="--max-old-space-size=2048",
                 NPM_CONFIG_OFFLINE="true", NPM_CONFIG_UPDATE_NOTIFIER="false")
    return value


def local_context(name: str) -> str:
    if not re.fullmatch(r"[A-Za-z0-9_.-]{1,80}", name):
        raise ValueError("Unsupported Docker context name")
    result = subprocess.run(["docker", "context", "inspect", name], capture_output=True, timeout=15,
                            check=True, env=clean_environment())
    value = json.loads(result.stdout)[0]
    if value["Endpoints"]["docker"]["Host"] not in LOCAL_DOCKER_HOSTS:
        raise ValueError("Only a known local Docker socket is allowed")
    return name


def docker_args(args: list[str]) -> list[str]:
    if args[0] != "docker":
        return args
    if DOCKER_CONTEXT is None:
        raise ValueError("Local Docker context has not been bound")
    local_context(DOCKER_CONTEXT)
    return ["docker", "--context", DOCKER_CONTEXT, *args[1:]]


def bind_docker() -> str:
    global DOCKER_CONTEXT
    value = subprocess.run(["docker", "context", "show"], capture_output=True, check=True,
                           timeout=15, env=clean_environment()).stdout.decode().strip()
    DOCKER_CONTEXT = local_context(value)
    config = Path(os.environ.get("USERPROFILE", str(Path.home()))) / ".docker/buildx/instances" / value
    if config.exists():
        raise ValueError("A custom named buildx instance requires explicit endpoint review")
    # Context-backed docker-driver builders use the already verified local socket.
    builder = command(["docker", "buildx", "inspect", value, "--format", "{{json .}}"], seconds=20)
    data = json.loads(builder.stdout)
    if data.get("Driver") != "docker" or any(n.get("Endpoint") != value for n in data.get("Nodes", [])) or not data.get("Nodes"):
        raise ValueError("The context-backed local Docker builder is required")
    return value


def command(args: list[str], *, seconds: int = 30, env: dict | None = None) -> subprocess.CompletedProcess:
    return subprocess.run(docker_args(args), capture_output=True, timeout=seconds, check=True,
                          env=clean_environment() if env is None else env)


def bounded(args: list[str], cwd: Path, log_path: Path, seconds: int, env: dict | None = None) -> dict:
    start = time.monotonic()
    minimum = shutil.disk_usage(ROOT).free
    reason = None
    with log_path.open("xb") as log:
        child = subprocess.Popen(docker_args(args), cwd=cwd, env=clean_environment() if env is None else env, stdout=log, stderr=subprocess.STDOUT,
                                 **({"creationflags": subprocess.CREATE_NEW_PROCESS_GROUP} if os.name == "nt" else {"start_new_session": True}))
        try:
            while child.poll() is None:
                minimum = min(minimum, shutil.disk_usage(ROOT).free)
                if minimum < RESERVE:
                    reason = "local storage reserve"
                    break
                if time.monotonic() - start > seconds:
                    reason = "owned process deadline"
                    break
                time.sleep(.5)
        finally:
            if child.poll() is None:
                if os.name == "nt":
                    subprocess.run(["taskkill.exe", "/PID", str(child.pid), "/T", "/F"], capture_output=True, timeout=15, check=True)
                else:
                    import signal
                    os.killpg(child.pid, signal.SIGTERM)
                child.wait(timeout=15)
    result = {"exit_code": child.returncode, "elapsed_seconds": round(time.monotonic() - start, 3),
              "minimum_free_bytes": minimum, "reserve_bytes": RESERVE, "stop_reason": reason,
              "log_sha256": sha(log_path)}
    if child.returncode or reason:
        raise RuntimeError("Owned local frontend command failed; private diagnostics retained")
    return result


def link_dependencies(destination: Path) -> None:
    origin = (ROOT / "apps/web/node_modules").resolve()
    if destination.exists() or destination.is_symlink():
        raise ValueError("Fresh frontend work directory required")
    if os.name == "nt":
        # These are fixed workspace/generated paths, not caller-provided shell text.
        for path in [origin, destination]:
            if not re.fullmatch(r"[A-Za-z]:\\[A-Za-z0-9_ .\\-]+", str(path)):
                raise ValueError("Unsupported Windows junction path")
        command(["cmd", "/d", "/c", "mklink", "/J", str(destination), str(origin)], seconds=15)
    else:
        destination.symlink_to(origin, target_is_directory=True)
    if destination.resolve() != origin:
        raise ValueError("Dependency link identity mismatch")


def compiled_inventory(output: Path) -> dict:
    result = {}
    for path in sorted(output.rglob("*")):
        if path.is_symlink() and not path.resolve().is_relative_to(output.resolve()):
            raise ValueError("Compiled output escapes its isolated directory")
        if not path.is_file():
            continue
        if path.suffix.lower() in {".js", ".mjs", ".cjs", ".json", ".html", ".css", ".map"}:
            text = path.read_text(encoding="utf-8")
            if any(pattern.search(text) for pattern in SECRET_PATTERNS):
                raise ValueError("Credential pattern detected in compiled output; value omitted")
        result[path.relative_to(output).as_posix()] = sha(path)
    if not (output / "server/index.mjs").is_file() or not result:
        raise ValueError("Compiled Node presentation entrypoint missing")
    return result


def verify_oci(archive: Path, fingerprint: str, schema: int) -> dict:
    with tarfile.open(archive, "r") as package:
        index = json.load(package.extractfile("index.json"))
        if len(index.get("manifests", [])) != 1:
            raise ValueError("One unambiguous OCI manifest required")
        checked = set()
        def blob(descriptor):
            digest = descriptor["digest"]
            if not re.fullmatch(r"sha256:[a-f0-9]{64}", digest):
                raise ValueError("Unexpected OCI descriptor")
            raw = package.extractfile("blobs/sha256/" + digest[7:]).read()
            if len(raw) != descriptor["size"] or "sha256:" + hashlib.sha256(raw).hexdigest() != digest:
                raise ValueError("OCI blob mismatch")
            checked.add(digest)
            return raw
        descriptor = index["manifests"][0]
        manifest = json.loads(blob(descriptor))
        config = json.loads(blob(manifest["config"]))
        for layer in manifest["layers"]:
            blob(layer)
        cfg = config["config"]
        if config["os"] != "linux" or config["architecture"] != "amd64" or cfg["User"] != "node":
            raise ValueError("Expected unprivileged Linux presentation image")
        if cfg["Labels"]["com.azums.source-sha256"] != fingerprint or cfg["Labels"]["com.azums.schema-version"] != str(schema):
            raise ValueError("OCI source/schema label mismatch")
        for pair in cfg.get("Env", []):
            if re.search(r"PASSWORD|SECRET|TOKEN|DATABASE|API_KEY|PROVIDER|TURNKEY|ALCHEMY|PAYSTACK|SMTP", pair.split("=", 1)[0], re.I):
                raise ValueError("Credential-bearing image environment rejected")
    return {"manifest_digest": descriptor["digest"], "config_digest": manifest["config"]["digest"],
            "blobs_verified": len(checked), "all_layer_digests_verified": True,
            "archive_sha256": sha(archive), "archive_bytes": archive.stat().st_size}


def frontend_inputs(source: Path, files: dict) -> dict:
    """Close relative source imports over frozen inputs, never the live repo.

    The documentation route imports the Rust contract outside apps/web. Copy
    that whole public contract tree and recursively include any other captured
    out-of-web relative module dependencies before the frontend compiler runs.
    """
    source = source.resolve()
    web = source / "apps/web"
    selected = {name for name in files if name.startswith(("apps/web/", "docs/contracts/"))}
    code = {".ts", ".tsx", ".js", ".jsx", ".mjs", ".mts", ".cts", ".cjs", ".css"}
    imports = re.compile(r'''(?:\bfrom\s*|\bimport\s*\(\s*|\brequire\s*\(\s*|\bimport\s*)["']([^"']+)["']''')
    pending = [name for name in selected if Path(name).suffix in code]
    visited = set()
    while pending:
        name = pending.pop()
        if name in visited:
            continue
        visited.add(name)
        for match in imports.finditer((source / name).read_text(encoding="utf-8")):
            specifier = match[1].split("?", 1)[0].split("#", 1)[0]
            if not specifier.startswith("."):
                continue
            target = ((source / name).parent / specifier).resolve()
            if not target.is_relative_to(source):
                raise ValueError("Relative frontend import escapes the frozen release: " + name)
            if target.is_relative_to(web):
                continue  # The complete captured frontend tree is already selected.
            candidates = [target]
            if not target.suffix:
                candidates += [Path(str(target) + suffix) for suffix in [".ts", ".tsx", ".js", ".jsx", ".mjs", ".json", ".d.ts", ".css"]]
                candidates += [target / ("index" + suffix) for suffix in [".ts", ".tsx", ".js", ".mjs", ".json"]]
            found = next((p.relative_to(source).as_posix() for p in candidates if p.is_file() and p.relative_to(source).as_posix() in files), None)
            if found is None:
                raise ValueError("Frontend relative import is not a frozen file: " + name + " -> " + specifier)
            if found not in selected:
                selected.add(found)
                if Path(found).suffix in code:
                    pending.append(found)
    return {name: files[name] for name in sorted(selected)}


def main(folder: Path | None, execute: bool, compile_only: bool = False) -> None:
    if not execute:
        print(json.dumps({"status": "INERT_LOCAL_FRONTEND_PACKAGE", "provider_requests": 0, "vps_sessions": 0, "deployed": False}))
        return
    if folder is None:
        raise ValueError("Frozen release folder required")
    folder = folder.resolve()
    manifest = verify(folder)
    fingerprint = manifest["source_fingerprint"]
    schema = manifest["schema_version"]
    if not re.fullmatch(r"[a-f0-9]{64}", fingerprint) or schema != 76:
        raise ValueError("Exact browser-wallet schema76 checkpoint required")
    source = folder / "source"
    if shutil.disk_usage(ROOT).free < RESERVE:
        raise RuntimeError("Local storage reserve required")
    for name in ["tools/hosted-renderer.mjs", "tools/frontend-html-policy.mjs", "tools/rsg02_frontend_runtime.mjs",
                 "docs/rsg02/proposals/browser-wallet-rollout/Dockerfile.frontend"]:
        if name not in manifest["files_sha256"]:
            raise ValueError("Frozen frontend packaging input missing: " + name)
    provenance = dependency_cache(source)
    attempt = folder / ("frontend-build-" + uuid.uuid4().hex[:10])
    attempt.mkdir(exist_ok=False)
    write(attempt / "dependency-cache.json", provenance)
    work = attempt / "work"
    web = work / "apps/web"
    web.mkdir(parents=True)
    work_inputs = frontend_inputs(source, manifest["files_sha256"])
    write(attempt / "frontend-work-input-hashes.json", work_inputs)
    for name, digest in work_inputs.items():
        target = work / name
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source / name, target)
        if sha(target) != digest:
            raise ValueError("Frontend work copy differs")
    link_dependencies(web / "node_modules")
    output = work / ".local/website-builds/browser_wallet/output"
    output.parent.mkdir(parents=True)
    env = clean_environment()
    env["AZUMS_WEB_OUTPUT_DIR"] = str(output)
    stage = "frontend_build"
    container = None
    status = "FAIL_NOT_DEPLOYABLE"
    try:
        build = bounded(["node", "node_modules/vite/bin/vite.js", "build"], web, attempt / "vite-build.log", 600, env)
        if dependency_cache(source) != provenance:
            raise ValueError("Dependency metadata changed while compiling")
        for name, digest in work_inputs.items():
            if sha(work / name) != digest:
                raise ValueError("Frontend build changed a frozen source input: " + name)
        outputs = compiled_inventory(output)
        write(attempt / "compiled-output-hashes.json", outputs)
        context = attempt / "context"
        context.mkdir()
        shutil.copytree(output, context / "output")
        (context / "tools").mkdir()
        for name in ["hosted-renderer.mjs", "frontend-html-policy.mjs"]:
            shutil.copyfile(source / "tools" / name, context / "tools" / name)
        dockerfile = source / "docs/rsg02/proposals/browser-wallet-rollout/Dockerfile.frontend"
        shutil.copyfile(dockerfile, context / "Dockerfile.frontend")
        shutil.copyfile(source / "tools/rsg02_frontend_runtime.mjs", context / "runtime-smoke.mjs")
        if compile_only:
            verify(folder)
            stage = "compiled_context_archive"
            files = {p.relative_to(context).as_posix(): sha(p) for p in sorted(context.rglob("*")) if p.is_file()}
            embedded = {"status": "COMPILED_PRESENTATION_ONLY_LINUX_ACCEPTANCE_PENDING", "source_fingerprint": fingerprint,
                        "schema_version": schema, "files_sha256": files, "provider_credentials": False,
                        "linux_runtime_verified": False, "deployed": False}
            write(context / "artifact.json", embedded)
            files["artifact.json"] = sha(context / "artifact.json")
            archive = attempt / "frontend-compiled-context.tar"
            with tarfile.open(archive, "x") as packed:
                for name, digest in sorted(files.items()):
                    path = context / name
                    if path.is_symlink() or sha(path) != digest:
                        raise ValueError("Compiled context changed or contains a symbolic link")
                    info = tarfile.TarInfo(name)
                    info.size = path.stat().st_size
                    info.mode = 0o644
                    with path.open("rb") as payload:
                        packed.addfile(info, payload)
            if archive.stat().st_size > 128 * 1024 * 1024:
                raise ValueError("Compiled frontend context exceeds the 128 MiB transport bound")
            with tarfile.open(archive) as packed:
                if {member.name for member in packed.getmembers()} != set(files):
                    raise ValueError("Compiled archive inventory differs")
                for member in packed:
                    if not member.isfile() or hashlib.sha256(packed.extractfile(member).read()).hexdigest() != files[member.name]:
                        raise ValueError("Compiled archive payload differs")
            status = "PASS_LOCAL_CREDENTIAL_FREE_FRONTEND_ARTIFACT"
            record = {"status": status, "source_fingerprint": fingerprint, "schema_version": schema,
                      "archive": archive.relative_to(folder).as_posix(), "archive_sha256": sha(archive),
                      "archive_bytes": archive.stat().st_size, "files_sha256": files,
                      "frontend_build": build, "compiled_files": len(outputs), "attempt": attempt.relative_to(folder).as_posix(),
                      "dependency_provenance": "Existing cache; matching frozen package/Bun lock and direct package versions; no fresh install or transitive integrity certification",
                      "build_environment": "Whitelist only; provider/billing variables excluded; no dependency installation fallback",
                      "docker_build_args": {"NODE_BASE": NODE, "SOURCE_FINGERPRINT": fingerprint, "SCHEMA_VERSION": str(schema)},
                      "docker_calls": 0, "provider_requests": 0, "vps_sessions": 0,
                      "linux_image_built": False, "linux_runtime_verified": False, "deployed": False, "pushed": False,
                      "limitations": ["This is compiled presentation source only, not an accepted Linux image.", "Build and verify the image inside an isolated Linux candidate before any staging replacement."]}
            write(attempt / "frontend-artifact.json", record)
            write(folder / "frontend-artifact.json", record)
            print(json.dumps({key: record[key] for key in ["status", "source_fingerprint", "archive", "archive_sha256", "archive_bytes"]}))
            return
        docker_context = bind_docker()
        cached = json.loads(command(["docker", "image", "inspect", NODE], seconds=15).stdout)[0]
        if cached["Os"] != "linux" or cached["Architecture"] != "amd64":
            raise ValueError("Cached pinned Linux Node base required; no pull fallback")
        archive = attempt / "frontend-verified-oci.tar"
        tag = "azums-browser-wallet-frontend:" + fingerprint[:16]
        stage = "image_build"
        args = ["docker", "buildx", "build", "--builder", docker_context, "--platform", "linux/amd64", "--network=none", "--pull=false",
                "--provenance=false", "--output", "type=oci,dest=" + str(archive), "-t", tag,
                "--build-arg", "NODE_BASE=" + NODE, "--build-arg", "SOURCE_FINGERPRINT=" + fingerprint,
                "--build-arg", "SCHEMA_VERSION=" + str(schema), "-f",
                str(source / "docs/rsg02/proposals/browser-wallet-rollout/Dockerfile.frontend"), str(context)]
        image_build = bounded(args, folder, attempt / "docker-build.log", 600)
        oci = verify_oci(archive, fingerprint, schema)
        stage = "image_load"
        command(["docker", "load", "--input", str(archive)], seconds=180)
        image = json.loads(command(["docker", "image", "inspect", tag], seconds=15).stdout)[0]
        if image["Id"] not in [oci["manifest_digest"], oci["config_digest"]] or image["Config"]["User"] != "node":
            raise ValueError("Loaded image identity differs from verified OCI")
        stage = "runtime_verification"
        container = "azums-browser-wallet-ui-proof-" + uuid.uuid4().hex[:10]
        probe = source / "tools/rsg02_frontend_runtime.mjs"
        run = ["docker", "run", "--name", container, "--label", "azums.test=browser-wallet-frontend",
               "--label", "azums.source=" + fingerprint, "--pull=never", "--network", "none", "--read-only",
               "--memory", "512m", "--cpus", "0.5", "--pids-limit", "128", "--cap-drop", "ALL",
               "--security-opt", "no-new-privileges:true", "--tmpfs", "/tmp:size=32m",
               "--mount", "type=bind,source=" + str(probe) + ",target=/tmp/runtime-smoke.mjs,readonly",
               image["Id"], "node", "/tmp/runtime-smoke.mjs"]
        runtime = command(run, seconds=90)
        proof = json.loads(runtime.stdout.decode().strip())
        if proof.get("status") != "PASS_ISOLATED_LINUX_PRESENTATION_RUNTIME":
            raise ValueError("Actual Linux presentation runtime failed")
        write(attempt / "runtime-proof.json", proof)
        verify(folder)
        status = "PASS_LOCAL_FRONTEND_IMAGE_AND_RUNTIME"
        record = {"status": status, "source_fingerprint": fingerprint, "schema_version": schema,
                  "image_id": image["Id"], "tag": tag, "archive": archive.relative_to(folder).as_posix(), **oci,
                  "frontend_build": build, "image_build": image_build, "compiled_files": len(outputs),
                  "dependency_provenance": "Existing cache; matching frozen package/Bun lock and direct package versions; no fresh install or transitive integrity certification",
                  "build_environment": "Whitelist only; no provider/billing variables; no dependency installation fallback",
                  "docker_context": docker_context, "docker_builder_driver": "docker",
                  "docker_build_network": "none", "runtime_network": "none", "provider_requests": 0,
                  "vps_sessions": 0, "deployed": False, "pushed": False,
                  "runtime_proof": (attempt / "runtime-proof.json").relative_to(folder).as_posix(),
                  "attempt": attempt.relative_to(folder).as_posix(),
                  "limitations": ["Host frontend compilation reuses the installed Windows tool cache; the exported JavaScript presentation is separately started and verified inside Linux.", "Anonymous presentation, assets and CSP only; authenticated customer/provider acceptance remains separate."]}
    finally:
        cleanup = None
        if container:
            inspected = subprocess.run(docker_args(["docker", "inspect", container]), capture_output=True, timeout=15, env=clean_environment())
            if inspected.returncode == 0:
                data = json.loads(inspected.stdout)[0]
                labels = data["Config"]["Labels"]
                if labels.get("azums.test") != "browser-wallet-frontend" or labels.get("azums.source") != fingerprint:
                    raise ValueError("Refusing cleanup of an unrelated container")
                if data["State"]["Running"]:
                    command(["docker", "stop", "--time", "3", container], seconds=15)
                command(["docker", "rm", container], seconds=15)
                cleanup = "owned_container_removed"
            else:
                cleanup = "not_found_or_inspection_failed"
                status = "FAIL_UNVERIFIED_OWNED_CONTAINER_CLEANUP"
        if status not in {"PASS_LOCAL_FRONTEND_IMAGE_AND_RUNTIME", "PASS_LOCAL_CREDENTIAL_FREE_FRONTEND_ARTIFACT"}:
            write(attempt / "failure.json", {"status": status, "stage": stage, "cleanup": cleanup,
                                           "provider_requests": 0, "vps_sessions": 0, "deployed": False})
    if status != "PASS_LOCAL_FRONTEND_IMAGE_AND_RUNTIME":
        raise RuntimeError("Local frontend image is not accepted; inspect retained attempt diagnostics")
    record["cleanup"] = cleanup
    write(attempt / "frontend-image.json", record)
    # The release-level pointer is one-use; never overwrite a prior accepted build.
    write(folder / "frontend-image.json", record)
    print(json.dumps({key: record[key] for key in ["status", "source_fingerprint", "image_id", "tag", "archive", "archive_sha256"]}))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path, nargs="?")
    parser.add_argument("--execute", action="store_true")
    parser.add_argument("--compile-only", action="store_true", help="Produce credential-free presentation tar only; no Docker calls")
    options = parser.parse_args()
    main(options.folder, options.execute, options.compile_only)
