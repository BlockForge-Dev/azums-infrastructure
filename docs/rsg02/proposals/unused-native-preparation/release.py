"""Local source and previously reviewed offline utility bindings."""
import sys
from pathlib import Path
from types import SimpleNamespace
from prepare_source import ROOT,HERE,BASE,SOURCE,manifest

OLD_HERE=ROOT/'docs/rsg02/proposals/staging-wallet-rollout'
sys.path.insert(0,str(OLD_HERE))
import native_window_release as native_parent
approved=native_parent.approved
previous=native_parent.validation.previous
validation=SimpleNamespace(ROOT=ROOT,HERE=OLD_HERE,BASE=BASE,SOURCE=SOURCE)


def save(path,value):
    import json
    with path.open('x',encoding='utf-8') as output:json.dump(value,output,indent=2)
