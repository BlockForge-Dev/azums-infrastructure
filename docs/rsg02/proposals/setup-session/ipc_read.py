"""Read a complete local IPC record without repeating its underlying action."""
import json,time


def read_json(path,seconds=5):
    deadline=time.monotonic()+seconds
    while True:
        try:return json.loads(path.read_text(encoding='utf-8-sig'))
        except (json.JSONDecodeError,FileNotFoundError):
            if time.monotonic()>=deadline:raise
            time.sleep(.02)
