"""Verify the prepared V2 M00 packet, not founder approval or legal facts.

Requires Python 3 and pypdf. Default is read-only; --report records local evidence.
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import json
import re
import subprocess
from datetime import datetime, timezone
from pathlib import Path

from pypdf import PdfReader

ROOT = Path(__file__).resolve().parents[1]
PACKET = ROOT / "docs/v2/m00"


def within_root(name: str) -> Path:
    path = (ROOT / name).resolve()
    if not path.is_relative_to(ROOT):
        raise ValueError("artifact path leaves workspace")
    return path


def digest(path: Path, mode: str = "exact") -> str:
    content = path.read_bytes()
    if mode == "crlf_to_lf":
        content = content.replace(b"\r\n", b"\n")
    elif mode != "exact":
        raise ValueError("unsupported digest mode")
    return hashlib.sha256(content).hexdigest()


def verify() -> dict:
    manifest = json.loads((PACKET / "artifact-manifest.json").read_text(encoding="utf-8"))
    if manifest["packet_version"] != "2.0.1" or manifest["founder_signed"]:
        raise ValueError("expected approval-recorded packet 2.0.1 with formal signature still pending")
    artifacts = manifest["artifacts"]
    if not artifacts:
        raise ValueError("empty artifact manifest")
    for name, record in artifacts.items():
        if digest(within_root(name), record["hash_mode"]) != record["sha256"]:
            raise ValueError(f"artifact digest mismatch: {name}")

    approval = json.loads((PACKET / "approvals/2.0.0-planning.json").read_text(encoding="utf-8"))
    if (
        approval["founder_name"] != "Obinna Victor"
        or approval["reviewed_packet_version"] != "2.0.0"
        or approval["approval_answer"] != "Approve the planning packet"
        or approval["formal_signature_provided"]
    ):
        raise ValueError("approval record differs from the explicit user reply")
    commit = approval["reviewed_source_commit"]
    if not re.fullmatch(r"[0-9a-f]{40}", commit):
        raise ValueError("invalid reviewed source commit")

    def reviewed_blob(name: str) -> bytes:
        within_root(name)
        return subprocess.run(
            ["git", "show", f"{commit}:{name}"], cwd=ROOT, capture_output=True, check=True
        ).stdout

    reviewed_manifest = reviewed_blob("docs/v2/m00/artifact-manifest.json")
    if hashlib.sha256(reviewed_manifest.replace(b"\r\n", b"\n")).hexdigest() != approval["reviewed_manifest_sha256"]:
        raise ValueError("approved packet digest does not match the reviewed Git snapshot")
    original = json.loads(reviewed_manifest)
    if original["packet_version"] != "2.0.0" or original["founder_signed"]:
        raise ValueError("reviewed snapshot has an unexpected approval state")
    for name in approval["approved_artifacts"]:
        record = original["artifacts"][name]
        blob = reviewed_blob(name)
        if record["hash_mode"] == "crlf_to_lf":
            blob = blob.replace(b"\r\n", b"\n")
        if hashlib.sha256(blob).hexdigest() != record["sha256"]:
            raise ValueError("reviewed artifact does not match the approved manifest")

    source = json.loads((ROOT / "docs/source/v2/source-manifest.json").read_text(encoding="utf-8"))
    records = source["source_files"]
    if len(records) != 6 or len({r["path"] for r in records}) != 6:
        raise ValueError("expected six distinct source PDFs")
    extracted = []
    for record in records:
        path = within_root(record["path"])
        if digest(path) != record["sha256"]:
            raise ValueError(f"source copy hash mismatch: {path.name}")
        pages = PdfReader(path).pages
        if len(pages) != record["pages"]:
            raise ValueError(f"source page count mismatch: {path.name}")
        extracted.append([re.sub(r"\s+", " ", p.extract_text() or "").strip() for p in pages])
    sections = [page for pages in extracted[:5] for page in pages]
    if extracted[5][1:] != sections:
        raise ValueError("combined blueprint sections differ from individual PDFs")

    with (PACKET / "product-lines.csv").open(encoding="utf-8", newline="") as stream:
        products = list(csv.DictReader(stream))
    if len(products) != 17 or len({p["id"] for p in products}) != 17:
        raise ValueError("product manifest inventory changed without verifier/version review")
    allowed = {"P0", "P1", "P2", "EXCLUDED_INITIAL"}
    for product in products:
        if product["launch_class"] not in allowed or not all(product.values()):
            raise ValueError("missing product scope, class, milestone or acceptance boundary")
        for milestone in product["delivery_milestones"].split(";"):
            if milestone not in {"POST_MAY", "NONE"} and not re.fullmatch(r"M(?:[0-2][0-9]|3[0-5])", milestone):
                raise ValueError("unknown V2 delivery milestone")

    roadmap = (ROOT / "docs/engineering/roadmap-status.md").read_text(encoding="utf-8")
    milestones = re.findall(r"^\| M(\d\d) \|", roadmap, flags=re.MULTILINE)
    if milestones != [f"{i:02d}" for i in range(36)]:
        raise ValueError("current roadmap must enumerate M00 through M35 once in order")
    documents = [ROOT / "README.md", ROOT / "docs/engineering/roadmap-status.md"]
    documents += list(PACKET.glob("*.md")) + [ROOT / "docs/source/v2/README.md"]
    for document in documents:
        for target in re.findall(r"\]\(([^)]+)\)", document.read_text(encoding="utf-8")):
            if target.startswith(("https://", "http://", "#")):
                continue
            target_path = (document.parent / target.split("#")[0]).resolve()
            if not target_path.is_relative_to(ROOT) or not target_path.exists():
                raise ValueError(f"invalid local link in {document.relative_to(ROOT)}")

    return {
        "milestone": "V2 M00",
        "packet_version": manifest["packet_version"],
        "checked_at_utc": datetime.now(timezone.utc).isoformat(),
        "scope": "local document and source integrity; not external acceptance",
        "integrity_status": "PASS",
        "source_pdfs": len(records),
        "combined_blueprint_matches_individual_sections": True,
        "artifacts_checked": len(artifacts),
        "product_lines": len(products),
        "roadmap_milestones": len(milestones),
        "packet_manifest_sha256": digest(PACKET / "artifact-manifest.json", "crlf_to_lf"),
        "founder_signed": False,
        "founder_name": approval["founder_name"],
        "planning_approval_recorded": True,
        "reviewed_packet_version": approval["reviewed_packet_version"],
        "reviewed_source_commit": commit,
        "reviewed_packet_digest_verified_against_git": True,
        "m00_acceptance": "OPEN",
        "open_items": [
            "Formal version-bound founder signature artifact; planning approval is recorded separately",
        ],
        "limitations": [
            "No signature, identity, incorporation, equity, budget or legal fact independently verified",
            "No V2 engineering, customer, provider or live-release certification",
        ],
    }


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--report", help="Optional evidence JSON path inside evidence/v2/m00")
    args = parser.parse_args()
    report = verify()
    if args.report:
        output = within_root(args.report)
        if not output.is_relative_to(ROOT / "evidence/v2/m00"):
            raise ValueError("report must be inside evidence/v2/m00")
        output.parent.mkdir(parents=True, exist_ok=True)
        output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print("PASS V2 M00 packet integrity: six PDFs, matching combined sections, 17 product lines and 36 milestones.")
    print("Planning approval recorded for Obinna Victor; M00 acceptance OPEN only for the formal signed-charter artifact.")


if __name__ == "__main__":
    main()
