"""Verify actual offline portable-image load; descriptors are not runtime IDs."""
import argparse
from pathlib import Path
import release


def main(folder):
    text=(release.OLD_HERE/'verify_native_oci_load.py').read_text()
    assert text.count('import native_window_release as release')==1
    text=text.replace('import native_window_release as release','import release')
    namespace={'__name__':'local_schema73_portable_load'}
    exec(compile(text,'local_schema73_portable_load','exec'),namespace)
    namespace['main'](folder)


if __name__=='__main__':
    parser=argparse.ArgumentParser();parser.add_argument('folder',type=Path)
    main(parser.parse_args().folder)
