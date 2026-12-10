"""Reuse the reviewed offline Linux builder for the frozen native-window source.

No SSH, provider API, registry push or deployed service is accessed. The builder
requires the final local component packet and the existing 8 GiB storage floor.
"""
from pathlib import Path


def main():
    path = Path(__file__).with_name('build_replacement_linux.py')
    source = path.read_text()
    replacements = {
        'import validate_replacement_local as gate': 'import native_window_release as gate',
        "root/'docs/rsg02/preparation-replacement-local-result.json'": "root/'docs/rsg02/native-window-local-result.json'",
        "'PASS_LOCAL_PREPARATION_REPLACEMENT_REPAIR_ONLY'": "'PASS_LOCAL_NATIVE_WINDOW_COMPONENT_GATES'",
        "'azums-preparation-replacement:'": "'azums-native-window:'",
        'Local preparation-replacement release candidate; no deployment authority': 'Local native-window release candidate; no deployment authority',
    }
    for old, new in replacements.items():
        assert source.count(old) == 1, old
        source = source.replace(old, new)
    namespace = {'__name__': 'offline_native_window_builder'}
    exec(compile(source, str(path), 'exec'), namespace)
    namespace['main']()


if __name__ == '__main__':
    main()
