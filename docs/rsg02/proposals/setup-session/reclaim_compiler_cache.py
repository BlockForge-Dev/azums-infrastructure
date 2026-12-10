"""Reclaim ONLY rebuildable Azums compiler outputs, never images/evidence/apps."""
import json,pathlib,subprocess,shutil
import release

def main():
    folder=release.BASE/'compiler-cache-reclaim';folder.mkdir()
    # Use the same existing pinned image and cache ID as the accepted build.
    source='''FROM rust:1.94.1-bookworm@sha256:6ae102bdbf528294bc79ad6e1fae682f6f7c2a6e6621506ba959f9685b308a55
WORKDIR /rsg02
COPY --from=cargo_vendor / /rsg02-vendor/
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY apps ./apps
RUN mkdir -p .cargo && printf '[source.crates-io]\\nreplace-with = "vendored-sources"\\n[source.vendored-sources]\\ndirectory = "/rsg02-vendor"\\n' > .cargo/config.toml
RUN --mount=type=cache,id=azums-rsg02-cargo-target,target=/rsg02/target,sharing=locked test "$(readlink -f /rsg02/target)" = /rsg02/target && cargo clean --locked --offline -p azums-api -p azums-identity -p azums-platform
'''
    dockerfile=folder/'Dockerfile';dockerfile.write_text(source,encoding='utf-8')
    before=shutil.disk_usage(release.ROOT).free
    with (folder/'cleanup.log').open('xb') as log:
        result=subprocess.run(['docker','buildx','build','--network=none','--pull=false','--progress=plain',
          '--build-context','cargo_vendor='+str(release.ROOT/'.local/rsg02/vendor'),'-f',str(dockerfile),str(release.SOURCE)],stdout=log,stderr=log,timeout=300)
    after=shutil.disk_usage(release.ROOT).free
    release.save(folder/'result.json',{'status':'PASS_REBUILDABLE_COMPILER_CACHE_RECLAIM' if result.returncode==0 else 'FAIL_LOCAL_CACHE_RECLAIM',
      'packages':['azums-api','azums-identity','azums-platform'],'resolved_cache_target':'/rsg02/target','free_before_bytes':before,'free_after_bytes_before_trim':after,
      'source_deleted':False,'evidence_deleted':False,'images_deleted':False,'applications_stopped':False,'provider_queries':0,'ssh_sessions':0})
    assert result.returncode==0,'Preserve failure; do not broaden deletion scope'
    print(json.dumps({'status':'PASS_REBUILDABLE_COMPILER_CACHE_RECLAIM','folder':str(folder)}))

if __name__=='__main__':main()
