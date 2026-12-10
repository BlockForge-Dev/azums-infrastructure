"""Resolve the reviewed clock module by file path, not inherited imports."""
import importlib.util
from pathlib import Path
path=Path(__file__).with_name('clock_alignment.py')
spec=importlib.util.spec_from_file_location('reviewed_setup_clock_alignment',path)
module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module)
align=module.align
