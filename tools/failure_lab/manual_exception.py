"""Repeatable local manual_exception experiment. No real chain verification."""
from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from check_v2_m28 import entry
if __name__=="__main__":entry('manual_exception')
