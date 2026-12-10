"""Load the exact private-case module, independent of inherited sys.path order."""
import importlib.util
import pathlib
import sys
HERE=pathlib.Path(__file__).resolve().parent
ROOT=HERE.parents[3]
EXPECTED_BASE=ROOT/'.local/rsg02/20261121T222247Z-5e023960/setup-session-local'
sys.path.insert(0,str(ROOT/'docs/rsg02/proposals/staging-wallet-rollout'))
spec=importlib.util.spec_from_file_location('reviewed_setup_session_capsule',HERE/'native_create_capsule.py')
capsule=importlib.util.module_from_spec(spec);spec.loader.exec_module(capsule)
assert capsule.BASE==EXPECTED_BASE,'The actual cleanup/relay module must use the reviewed case root'
