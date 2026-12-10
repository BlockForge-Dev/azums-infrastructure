"""Capture local RSG-01 pre-change facts without touching providers or old evidence."""
from pathlib import Path
import ctypes
import hashlib
import json
import os
import platform
import shutil
import subprocess
import time
import uuid
import zipfile

ROOT = Path(__file__).resolve().parents[1]

def protect_private(folder):
    if os.name=='nt':
        owner=subprocess.check_output(['whoami'],text=True).strip()
        subprocess.run(['icacls',str(folder),'/inheritance:r','/grant:r',owner+':(OI)(CI)F','SYSTEM:(OI)(CI)F'],check=True,stdout=subprocess.DEVNULL)


def command(args):
    return subprocess.check_output(args, cwd=ROOT, text=True, stderr=subprocess.STDOUT).strip()


def sources():
    paths = command(["git", "ls-files", "--cached", "--others", "--exclude-standard", "-z"]).split("\0")
    return {p: hashlib.sha256((ROOT/p).read_bytes()).hexdigest() for p in sorted(set(paths))
            if p and (p.startswith(("apps/", "crates/", "migrations/", "tools/", "docs/contracts/", "sdk/", "infra/", ".github/", ".cargo/"))
                      or p in ("Cargo.toml", "Cargo.lock", "compose.yaml", "rust-toolchain.toml", "deny.toml")) and (ROOT/p).is_file()}


def hardware():
    result = {"os": platform.platform(), "architecture": platform.machine(),
              "logical_cpus": os.cpu_count(), "storage": dict(zip(("total", "used", "free"), shutil.disk_usage(ROOT)))}
    if os.name == "nt":
        class Memory(ctypes.Structure):
            _fields_ = [("length", ctypes.c_ulong), ("load", ctypes.c_ulong)] + [(k, ctypes.c_ulonglong) for k in
                ("physical_total", "physical_available", "page_total", "page_available", "virtual_total", "virtual_available", "extended_available")]
        m = Memory(); m.length = ctypes.sizeof(m)
        assert ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(m))
        result["memory_bytes"] = {k: getattr(m, k) for k in ("physical_total", "physical_available")}
        import winreg
        with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0") as key:
            result["cpu"] = winreg.QueryValueEx(key, "ProcessorNameString")[0].strip()
    info = json.loads(command(["docker", "info", "--format", '{{json .}}']))
    result["docker"] = {k: info[k] for k in ("ServerVersion", "NCPU", "MemTotal", "OperatingSystem", "KernelVersion", "ContainersRunning")}
    result["versions"] = {label: command(args) for label, args in {
        "rustc": ["rustc", "--version"], "cargo": ["cargo", "--version"],
        "node": ["node", "--version"], "python": ["python", "--version"],
        "compose": ["docker", "compose", "version"]}.items()}
    return result


def capture():
    folder = ROOT/".local/rsg01"/(time.strftime("%Y%m%dT%H%M%S")+"-"+uuid.uuid4().hex[:8])
    folder.mkdir(parents=True)
    previous = ROOT/"evidence/local-financial-acceptance/2026-11-21/local-funded-system"
    report = json.loads((previous/"validation.json").read_text())
    manifest = json.loads((previous/"source-hashes.json").read_text())
    mismatches = [p for p, h in manifest.items() if not (ROOT/p).is_file() or hashlib.sha256((ROOT/p).read_bytes()).hexdigest()!=h]
    assert not mismatches, mismatches
    archive = ROOT/report["source_archive"]
    assert hashlib.sha256(archive.read_bytes()).hexdigest()==report["source_archive_sha256"]
    with zipfile.ZipFile(archive) as z:
        assert z.testzip() is None
        assert all(hashlib.sha256(z.read(p)).hexdigest()==h for p,h in manifest.items())
    retained = json.loads((previous/"retained-backend-source-hashes.json").read_text())
    difference = sorted(p for p in set(manifest)|set(retained) if manifest.get(p)!=retained.get(p))
    assert difference == sorted(report["component_validation"]["frontend_only_changes"])
    source = sources()
    (folder/"baseline-source-hashes.json").write_text(json.dumps(source, indent=2)+"\n")
    status = command(["git", "status", "--porcelain=v1", "--untracked-files=all"])
    (folder/"baseline-working-tree.txt").write_text(status+"\n")
    inventory = {str(p.relative_to(ROOT)).replace("\\", "/"): len(p.read_bytes()) for base in ("apps", "crates", "migrations", "tools")
                 for p in (ROOT/base).rglob("*") if p.is_file() and not any(n in p.parts for n in ("node_modules", ".output", "dist", ".nitro", "__pycache__", ".tanstack"))
                 and p.suffix in (".rs", ".sql", ".py", ".ts", ".tsx", ".toml", ".cjs", ".json")}
    (folder/"architecture-file-inventory.json").write_text(json.dumps(inventory, indent=2)+"\n")
    result = {"status": "PASS", "scope": "PRE_IMPLEMENTATION_BASELINE", "captured_epoch": time.time(),
              "base_commit": command(["git", "rev-parse", "HEAD"]), "branch": command(["git", "branch", "--show-current"]),
              "previous_source_files_verified": len(manifest), "previous_archive_verified": True,
              "previous_component_difference_verified": difference, "baseline_source_files": len(source),
              "hardware": hardware(), "real_provider_requests": 0, "pushed": False, "vps_used": False}
    (folder/"baseline.json").write_text(json.dumps(result, indent=2)+"\n")
    print(json.dumps({"status":"PASS", "folder":str(folder.relative_to(ROOT)), "previous_source_files_verified":len(manifest)}), flush=True)
    return folder


if __name__ == "__main__":
    capture()
