#!/usr/bin/env python3
"""Run and preserve a high-resolution virtual wheel sequence and compositor inventory."""

from __future__ import annotations

import datetime as dt
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent
LOG = ROOT / "input-log.jsonl"
DEVICE = "ElectroCAD UX Critic Virtual Wheel"


def record(event: str, **fields: object) -> None:
    payload = {"time": dt.datetime.now().astimezone().isoformat(timespec="milliseconds"),
               "event": event, **fields}
    with LOG.open("a", encoding="utf-8") as stream:
        stream.write(json.dumps(payload, ensure_ascii=False) + "\n")


def devices() -> dict[str, object]:
    raw = subprocess.run(["hyprctl", "devices", "-j"], capture_output=True, text=True, check=True)
    return json.loads(raw.stdout)


def main() -> None:
    direction, notches, label = int(sys.argv[1]), int(sys.argv[2]), sys.argv[3]
    before = devices()
    result = subprocess.run([sys.executable, str(ROOT / "virtual_wheel.py"),
                             str(direction), str(notches)], capture_output=True, text=True)
    after = devices()
    messages = [json.loads(line) for line in result.stdout.splitlines() if line.strip()]
    data = {
        "label": label,
        "direction": "down" if direction < 0 else "up",
        "notches": notches,
        "event_type": "EV_REL",
        "event_code": "REL_WHEEL_HI_RES",
        "value_per_notch": 120 * direction,
        "device": DEVICE,
        "method": "python-evdev UInput over /dev/uinput; injected compositor input, not physical hardware",
        "stdout_events": messages,
        "returncode": result.returncode,
        "stderr": result.stderr.strip(),
        "hyprland_devices_before": before,
        "hyprland_devices_after": after,
        "hyprland_lists_injected_device_before": any(DEVICE.lower() in item.get("name", "").lower()
                                                       for item in before.get("mice", [])),
        "hyprland_lists_injected_device_after": any(DEVICE.lower() in item.get("name", "").lower()
                                                      for item in after.get("mice", [])),
    }
    record("virtual-wheel-sequence", **data)
    print(json.dumps({k: data[k] for k in (
        "label", "direction", "notches", "event_type", "event_code", "value_per_notch",
        "method", "returncode", "stderr", "hyprland_lists_injected_device_before",
        "hyprland_lists_injected_device_after")}, indent=2))
    if result.returncode:
        raise SystemExit(result.returncode)


if __name__ == "__main__":
    main()
