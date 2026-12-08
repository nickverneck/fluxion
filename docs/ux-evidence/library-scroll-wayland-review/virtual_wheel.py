#!/usr/bin/env python3
"""Emit synthetic high-resolution wheel notches through Linux /dev/uinput."""

from __future__ import annotations

import glob
import json
import sys
import time
from pathlib import Path

from evdev import UInput, ecodes as e


def matching_event_nodes(device_name: str) -> list[str]:
    nodes = []
    for name_path in glob.glob("/sys/class/input/event*/device/name"):
        try:
            if Path(name_path).read_text(encoding="utf-8").strip() == device_name:
                nodes.append("/dev/input/" + Path(name_path).parent.parent.name)
        except OSError:
            pass
    return sorted(nodes)


def main() -> None:
    direction = int(sys.argv[1])
    notches = int(sys.argv[2])
    if direction not in (-1, 1) or notches < 1 or notches > 32:
        raise SystemExit("usage: virtual_wheel.py -1|1 1..=32")

    device_name = "ElectroCAD UX Critic Virtual Wheel"
    before = matching_event_nodes(device_name)
    capabilities = {e.EV_REL: [e.REL_WHEEL, e.REL_WHEEL_HI_RES]}
    ui = UInput(capabilities, name=device_name, vendor=0x1, product=0x1, version=1)
    try:
        time.sleep(0.35)
        event_nodes = matching_event_nodes(device_name)
        print(json.dumps({"event": "uinput-device-ready", "device": device_name,
                          "created_event_nodes": [x for x in event_nodes if x not in before],
                          "all_matching_event_nodes": event_nodes,
                          "interface": "/dev/uinput", "event_type": "EV_REL",
                          "event_code": "REL_WHEEL_HI_RES"}), flush=True)
        for ordinal in range(1, notches + 1):
            value = 120 * direction
            ui.write(e.EV_REL, e.REL_WHEEL_HI_RES, value)
            ui.syn()
            print(json.dumps({"event": "wheel", "ordinal": ordinal, "count": notches,
                              "event_type": "EV_REL", "event_code": "REL_WHEEL_HI_RES",
                              "value": value, "direction": "down" if direction < 0 else "up",
                              "device": device_name, "method": "python-evdev UInput via /dev/uinput; injected, not physical"}),
                  flush=True)
            time.sleep(0.12)
    finally:
        ui.close()
        time.sleep(0.3)
        print(json.dumps({"event": "uinput-device-closed", "device": device_name,
                          "remaining_matching_event_nodes": matching_event_nodes(device_name)}),
              flush=True)


if __name__ == "__main__":
    main()
