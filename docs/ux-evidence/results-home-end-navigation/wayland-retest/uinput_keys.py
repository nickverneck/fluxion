#!/usr/bin/env python3
"""Send actual Linux evdev key events through a temporary virtual keyboard."""
import datetime
import json
import sys
import time
from pathlib import Path

from evdev import UInput, ecodes

OUT = Path(__file__).resolve().parent
KEYS = {
    "HOME": ecodes.KEY_HOME,
    "END": ecodes.KEY_END,
    "TAB": ecodes.KEY_TAB,
    "ENTER": ecodes.KEY_ENTER,
    "SPACE": ecodes.KEY_SPACE,
}

if len(sys.argv) < 2:
    raise SystemExit("usage: uinput_keys.py HOME|END [HOME|END ...]")
requested = [key.upper() for key in sys.argv[1:]]
unknown = [key for key in requested if key not in KEYS]
if unknown:
    raise SystemExit(f"unsupported key names: {unknown}")

def stamp():
    return datetime.datetime.now().astimezone().isoformat(timespec="milliseconds")

events = []
with UInput({ecodes.EV_KEY: sorted(set(KEYS[key] for key in requested))}, name="Codex evdev review keyboard") as device:
    time.sleep(0.25)
    for key in requested:
        code = KEYS[key]
        device.write(ecodes.EV_KEY, code, 1)
        device.syn()
        events.append({"at": stamp(), "key": key, "state": "pressed", "event_code": code})
        time.sleep(0.12)
        device.write(ecodes.EV_KEY, code, 0)
        device.syn()
        events.append({"at": stamp(), "key": key, "state": "released", "event_code": code})
        time.sleep(0.4)

path = OUT / "uinput-key-events.jsonl"
with path.open("a", encoding="utf-8") as log:
    for event in events:
        log.write(json.dumps(event, ensure_ascii=False) + "\n")
print(json.dumps({"device": "Codex evdev review keyboard", "events": events}, ensure_ascii=False))
