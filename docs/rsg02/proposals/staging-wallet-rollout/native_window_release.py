"""Source/utility adapter for local artifact preparation, not execution authority."""
from types import SimpleNamespace
import validate_native_window as validation

ROOT, BASE, SOURCE = validation.ROOT, validation.BASE, validation.SOURCE
manifest = validation.manifest
approved = SimpleNamespace(f=validation.previous.helper)
