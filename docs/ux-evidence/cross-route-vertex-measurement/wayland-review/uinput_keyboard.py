#!/usr/bin/env python3
"""Send named key events through a short-lived evdev virtual keyboard."""
import json
import sys
import time
from datetime import datetime
from pathlib import Path
from evdev import UInput, ecodes as e

OUT = Path(__file__).resolve().parent
KEYS = {
    "enter": e.KEY_ENTER,
    "space": e.KEY_SPACE,
    "tab": e.KEY_TAB,
    "a": e.KEY_A,
    "2": e.KEY_2,
    "left_ctrl": e.KEY_LEFTCTRL,
}
sequence = sys.argv[1:]
unknown = [name for name in sequence if name not in KEYS]
if unknown:
    raise SystemExit(f"unknown keys: {unknown}")
ui = UInput(
    {e.EV_KEY: list(KEYS.values())},
    name="ElectroCAD Cross-route Critic Keyboard",
    vendor=0x1209,
    product=0xECAD,
    version=1,
)
try:
    time.sleep(0.35)
    with (OUT / "keyboard-events.jsonl").open("a", encoding="utf-8") as log:
        for name in sequence:
            code = KEYS[name]
            ui.write(e.EV_KEY, code, 1)
            ui.syn()
            time.sleep(0.05)
            ui.write(e.EV_KEY, code, 0)
            ui.syn()
            item = {
                "at": datetime.now().astimezone().isoformat(timespec="milliseconds"),
                "key": name,
                "evdev_code": code,
                "readable_device": ui.device is not None,
            }
            log.write(json.dumps(item) + "\n")
            log.flush()
            print(json.dumps(item), flush=True)
            time.sleep(0.12)
finally:
    ui.close()
