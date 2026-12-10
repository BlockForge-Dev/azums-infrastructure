"""Verify the portable image's actual local load and runtime-config identity."""
import argparse
import hashlib
import json
import subprocess
import uuid
from pathlib import Path
import native_window_release as release


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main(folder):
    folder = folder.resolve()
    assert folder.is_relative_to(release.BASE)
    r = json.loads((folder/'release-image.json').read_text())
    assert r['source_sha256'] == release.approved.f.fingerprint(release.manifest())
    archive = release.ROOT/r['archive']
    assert archive.is_relative_to(folder) and sha(archive) == r['archive_sha256']
    load_log = folder/('portable-load-'+uuid.uuid4().hex[:8]+'.log')
    with load_log.open('xb') as log:
        loaded = subprocess.run(['docker','image','load','--input',str(archive)], stdout=log, stderr=log, timeout=120)
    assert loaded.returncode == 0, 'Portable load failed locally; do not upload'
    original = json.loads(subprocess.check_output(['docker','image','inspect',r['image_id']],timeout=30))[0]
    assert 'Loaded image: '+r['tag'] in load_log.read_text(), 'Expected archive tag was not loaded'
    portable = json.loads(subprocess.check_output(['docker','image','inspect',r['tag']],timeout=30))[0]
    assert portable['Id'] in {r['oci_config_digest'],r['oci_manifest_digest'],r['image_id']}, 'Unexpected image identity after portable load'
    assert original['RootFS']['Layers'] == portable['RootFS']['Layers']
    assert original['Config'] == portable['Config'], 'Portable runtime configuration differs; actual new-image startup is required'
    assert portable['Config']['Labels']['com.azums.accepted-source'] == r['source_sha256']
    assert portable['Config']['User'] == '10001:10001'
    record = {'status':'PASS_LOCAL_NATIVE_PORTABLE_IMAGE_LOAD','source_sha256':r['source_sha256'],
              'built_image_id':r['image_id'],'portable_loaded_image_id':portable['Id'],
              'rootfs_layers_identical':True,'entire_runtime_configuration_identical':True,
              'verified_local_image_ids':sorted({r['image_id'],portable['Id']}),
              'archive_descriptor_ids':{'manifest':r['oci_manifest_digest'],'config':r['oci_config_digest']},
              'image_id_basis':'actual Docker load/tag inspection; descriptor IDs are not assumed runnable',
              'archive_sha256':sha(archive),'load_log_sha256':sha(load_log),
              'provider_requests':0,'ssh_sessions':0,'deployed':False}
    with (folder/'portable-load-proof.json').open('x') as output:
        json.dump(record,output,indent=2)
    print(json.dumps(record),flush=True)


if __name__ == '__main__':
    parser=argparse.ArgumentParser()
    parser.add_argument('folder',type=Path)
    main(parser.parse_args().folder)
