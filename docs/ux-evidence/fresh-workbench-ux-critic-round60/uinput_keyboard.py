#!/usr/bin/env python3
"""Send named synthetic evdev keyboard events for native UI review."""
import json, sys, time
from datetime import datetime
from pathlib import Path
from evdev import UInput, ecodes as e

OUT = Path(__file__).resolve().parent
DEVICE_NAME = 'ElectroCAD Round 60 UX Critic Keyboard'
KEYS = {
    'enter': e.KEY_ENTER, 'space': e.KEY_SPACE, 'tab': e.KEY_TAB,
    'home': e.KEY_HOME, 'end': e.KEY_END, 'left': e.KEY_LEFT,
    'right': e.KEY_RIGHT, 'up': e.KEY_UP, 'down': e.KEY_DOWN,
    'a': e.KEY_A, '2': e.KEY_2, 'left_ctrl': e.KEY_LEFTCTRL,
}
seq = sys.argv[1:]
unknown = [x for x in seq if x not in KEYS]
if unknown: raise SystemExit(f'unknown keys: {unknown}')
ui = UInput({e.EV_KEY: list(KEYS.values())}, name=DEVICE_NAME, vendor=0x1209, product=0xECAD, version=1)
try:
    time.sleep(.35)
    with (OUT/'keyboard-events.jsonl').open('a', encoding='utf-8') as f:
        for key in seq:
            code=KEYS[key]
            ui.write(e.EV_KEY,code,1);ui.syn();time.sleep(.06)
            ui.write(e.EV_KEY,code,0);ui.syn()
            row={'at':datetime.now().astimezone().isoformat(timespec='milliseconds'),'key':key,'evdev_code':code,'device_name':DEVICE_NAME,'event_path':'/dev/uinput','vendor':'0x1209','product':'0xecad'}
            f.write(json.dumps(row)+'\n');f.flush();print(json.dumps(row),flush=True)
            time.sleep(.18)
finally: ui.close()
