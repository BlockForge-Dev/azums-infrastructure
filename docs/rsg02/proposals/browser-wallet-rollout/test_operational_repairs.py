from pathlib import Path
import copy
import hashlib
import io
import json
import uuid
import unittest
import tarfile
from unittest.mock import patch
from image_identity import archive_identity, verify_metadata, verify_loaded
from common import ROOT
import local_backup

SOURCE = "e" * 64
TAG = "azums-browser-wallet76-ui:" + SOURCE[:16]


def fixture(path, tamper=False):
    data = b"synthetic root filesystem bytes"
    config = {"os": "linux", "architecture": "amd64", "rootfs": {"type": "layers", "diff_ids": ["sha256:" + hashlib.sha256(data).hexdigest()]},
              "config": {"User": "node", "Cmd": ["node", ".output/server/index.mjs"], "WorkingDir": "/app",
                         "Labels": {"com.azums.source-sha256": SOURCE, "com.azums.schema": "76", "com.azums.role": "credential-free-presentation"}}}
    raw = json.dumps(config).encode()
    digest = "sha256:" + hashlib.sha256(raw).hexdigest()
    manifest = [{"Config": "config.json", "RepoTags": [TAG], "Layers": ["layer.tar"]}]
    with tarfile.open(path, "w") as out:
        for name, body in [("config.json", raw), ("layer.tar", b"tampered" if tamper else data), ("manifest.json", json.dumps(manifest).encode())]:
            entry = tarfile.TarInfo(name)
            entry.size = len(body)
            out.addfile(entry, io.BytesIO(body))
    return config, digest


class ExactIdentityTests(unittest.TestCase):
    def setUp(self):
        self.folder = ROOT / ".local/rsg02" / ("control-content-test-" + uuid.uuid4().hex)
        self.folder.mkdir(parents=True)
        self.archive = self.folder / "image.tar"
        self.config, self.digest = fixture(self.archive)
        self.identity = archive_identity(self.archive, TAG)
        self.actual = {"Id": "sha256:" + "a" * 64, "Os": "linux", "Architecture": "amd64", "Config": self.config["config"], "RootFS": {"Type": "layers", "Layers": self.config["rootfs"]["diff_ids"]}}

    def test_archive_hash_and_rootfs(self):
        self.assertEqual(self.identity["config_digest"], self.digest)
        self.assertEqual(self.identity["verified_layer_diff_ids"], self.config["rootfs"]["diff_ids"])

    def test_containerd_id_distinct_from_config_is_truthful(self):
        result = verify_metadata(self.identity, self.actual, SOURCE, "credential-free-presentation", "node")
        self.assertFalse(result["image_id_equals_config_digest"])
        self.assertEqual(result["image_id"], self.actual["Id"])

    def test_loaded_configuration_substitution_rejected(self):
        for key, value in [("User", "root"), ("Env", ["SECRET=bad"]), ("Cmd", ["unsafe"]), ("Labels", {})]:
            actual = copy.deepcopy(self.actual)
            actual["Config"][key] = value
            with self.assertRaises(AssertionError):
                verify_metadata(self.identity, actual, SOURCE, "credential-free-presentation", "node")

    def test_loaded_rootfs_substitution_rejected(self):
        actual = copy.deepcopy(self.actual)
        actual["RootFS"]["Layers"] = ["sha256:" + "f" * 64]
        with self.assertRaises(AssertionError):
            verify_metadata(self.identity, actual, SOURCE, "credential-free-presentation", "node")

    def test_tampered_layer_rejected(self):
        path = self.folder / "tampered.tar"
        fixture(path, tamper=True)
        with self.assertRaises(AssertionError):
            archive_identity(path, TAG)

    def test_loaded_immutable_id_export_exact_bytes_verified(self):
        owner = self
        class Fake:
            def metadata(self, tag):
                owner.assertEqual(tag, TAG)
                return owner.actual
            def command(self, args, timeout):
                owner.assertEqual(args[-1], owner.actual["Id"])
                Path(args[4]).write_bytes(owner.archive.read_bytes())
        result = verify_loaded(Fake(), self.archive, TAG, self.folder, SOURCE, "credential-free-presentation", "node")
        self.assertTrue(result["exact_loaded_config_bytes_verified"])

    def test_wrong_tag_rejected(self):
        with self.assertRaises(AssertionError):
            archive_identity(self.archive, "other:tag")

    def test_config_bytes_substitution_rejected_even_with_same_runtime_config(self):
        replaced = self.folder / "different-config-bytes.tar"
        with tarfile.open(self.archive) as original, tarfile.open(replaced, "w") as output:
            for entry in original.getmembers():
                raw = original.extractfile(entry).read()
                if entry.name == "config.json":
                    value = json.loads(raw)
                    value["created"] = "different source config bytes"
                    raw = json.dumps(value).encode()
                entry.size = len(raw)
                output.addfile(entry, io.BytesIO(raw))
        owner = self
        class Fake:
            def metadata(self, tag):return owner.actual
            def command(self, args, timeout):Path(args[4]).write_bytes(replaced.read_bytes())
        with self.assertRaisesRegex(AssertionError, "loaded image config bytes differ"):
            verify_loaded(Fake(), self.archive, TAG, self.folder, SOURCE, "credential-free-presentation", "node")

    def test_mixed_newline_and_unicode_sql_preserves_exact_statement(self):
        statement = "BEGIN;\r\n-- Jos\u00e9: exact source bytes\nSELECT 1;\r\nCOMMIT;\n"
        path = self.folder / "atomic76.sql"
        path.write_bytes(statement.encode("utf-8"))
        self.assertNotEqual(path.read_text(encoding="utf-8"), statement)
        self.assertEqual(path.read_bytes().decode("utf-8"), statement)
        source = (ROOT / "docs/rsg02/proposals/browser-wallet-rollout/deploy_remote.py").read_text(encoding="utf-8")
        self.assertIn("statement=(folder/'atomic76.sql').read_bytes().decode('utf-8');assert statement==atomic_upgrade(Path(plan['candidate'])/'source')", source)

    def test_utc_comparison_keeps_exact_financial_and_journal_values(self):
        actual = {"tables": {"financial_records": "1|exact-hash", "_sqlx_migrations": "74|exact-journal"}, "sequences": []}
        queries = []
        def sql(statement):
            queries.append(statement)
            self.assertEqual(statement, "SET TIME ZONE 'UTC';\nSELECT exact unchanged projection;")
            return actual
        def original(callback, columns):
            self.assertEqual(columns, {"financial_records": ["amount_minor"]})
            return callback("SELECT exact unchanged projection;")
        with patch.object(local_backup, "snapshot", original):
            result = local_backup.restored_snapshot(sql, {"financial_records": ["amount_minor"]})
        self.assertIs(result, actual)
        self.assertEqual(len(queries), 1)

    def test_snapshot_failure_is_not_hidden_by_timezone_setting(self):
        with patch.object(local_backup, "snapshot", side_effect=AssertionError("financial row mismatch")):
            with self.assertRaisesRegex(AssertionError, "financial row mismatch"):
                local_backup.restored_snapshot(lambda statement: None, {})


if __name__ == "__main__":
    unittest.main()
