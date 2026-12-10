"""Exact Docker-save content identity, independent of Docker's inspect ID kind."""
from pathlib import Path, PurePosixPath
import gzip
import hashlib
import json
import re
import tarfile

DIGEST = re.compile(r"sha256:[0-9a-f]{64}\Z")


def sha(path):
    result = hashlib.sha256()
    with Path(path).open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            result.update(block)
    return result.hexdigest()


def member(archive, name):
    path = PurePosixPath(name)
    assert not path.is_absolute() and ".." not in path.parts and name
    selected = archive.getmember(name)
    assert selected.isfile(), "only regular archive inputs accepted"
    return archive.extractfile(selected)


def archive_identity(path, tag=None):
    """Hash config bytes and every uncompressed rootfs layer, never extract."""
    with tarfile.open(path, "r:*") as archive:
        names = [row.name for row in archive.getmembers()]
        assert len(names) == len(set(names)), "duplicate archive names rejected"
        manifests = json.load(member(archive, "manifest.json"))
        assert len(manifests) == 1
        manifest = manifests[0]
        if tag is not None:
            assert manifest["RepoTags"] == [tag], "wrong candidate tag"
        raw = member(archive, manifest["Config"]).read()
        assert len(raw) < 1024 * 1024
        config = json.loads(raw)
        assert config["os"] == "linux" and config["architecture"] == "amd64"
        root = config["rootfs"]
        assert root["type"] == "layers"
        assert len(root["diff_ids"]) == len(manifest["Layers"])
        assert len(manifest["Layers"]) == len(set(manifest["Layers"]))
        calculated = []
        for name, expected in zip(manifest["Layers"], root["diff_ids"]):
            assert DIGEST.fullmatch(expected)
            source = member(archive, name)
            prefix = source.read(4)
            source.seek(0)
            assert prefix != b"\x28\xb5\x2f\xfd", "zstd layer unsupported; fail closed"
            layer = gzip.GzipFile(fileobj=source) if prefix[:2] == b"\x1f\x8b" else source
            digest = hashlib.sha256()
            for block in iter(lambda: layer.read(1024 * 1024), b""):
                digest.update(block)
            actual = "sha256:" + digest.hexdigest()
            assert actual == expected, "rootfs layer content differs from config"
            calculated.append(actual)
        return {"archive_sha256": sha(path), "config_digest": "sha256:" + hashlib.sha256(raw).hexdigest(),
                "configuration": config["config"], "rootfs": root,
                "os": config["os"], "architecture": config["architecture"],
                "verified_layer_diff_ids": calculated}


def verify_metadata(expected, actual, source, role, user):
    assert DIGEST.fullmatch(actual["Id"]), "immutable actual image ID required"
    assert actual["Os"] == expected["os"] == "linux"
    assert actual["Architecture"] == expected["architecture"] == "amd64"
    assert actual["Config"] == expected["configuration"], "loaded runtime configuration differs"
    assert actual["RootFS"]["Type"] == expected["rootfs"]["type"]
    assert actual["RootFS"]["Layers"] == expected["rootfs"]["diff_ids"], "loaded rootfs differs"
    config = actual["Config"]
    assert config["User"] == user
    assert config["Labels"]["com.azums.source-sha256"] == source
    assert config["Labels"]["com.azums.schema"] == "76"
    assert config["Labels"]["com.azums.role"] == role
    assert not config.get("Entrypoint") and not config.get("Volumes")
    return {"image_id": actual["Id"], "config_digest": expected["config_digest"],
            "image_id_equals_config_digest": actual["Id"] == expected["config_digest"],
            "runtime_configuration_equal": True, "rootfs_equal": True,
            "rootfs_layers": expected["verified_layer_diff_ids"]}


def verify_loaded(candidate, archive, tag, folder, source, role, user):
    expected = archive_identity(archive, tag)
    actual = candidate.metadata(tag)
    verified = verify_metadata(expected, actual, source, role, user)
    export = folder / "loaded-immutable-image.tar"
    assert not export.exists()
    candidate.command(["docker", "image", "save", "--output", str(export), actual["Id"]], timeout=180)
    loaded = archive_identity(export)
    assert loaded["config_digest"] == expected["config_digest"], "loaded image config bytes differ"
    assert loaded["rootfs"] == expected["rootfs"]
    assert loaded["configuration"] == expected["configuration"]
    verified.update(loaded_export_sha256=loaded["archive_sha256"], loaded_export=str(export),
                    archive_sha256=expected["archive_sha256"], exact_loaded_config_bytes_verified=True)
    return verified
