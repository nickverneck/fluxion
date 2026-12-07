#!/usr/bin/env python3
"""Emit one compositor-visible synthetic high-resolution wheel notch, then remove device."""
import sys
import time
from evdev import UInput, ecodes as e

capabilities = {e.EV_REL: [e.REL_WHEEL, e.REL_WHEEL_HI_RES]}
direction = int(sys.argv[1]) if len(sys.argv) > 1 else -1
notches = int(sys.argv[2]) if len(sys.argv) > 2 else 1
if direction not in (-1, 1):
    raise SystemExit("direction must be -1 (down) or 1 (up)")
if notches < 1 or notches > 10:
    raise SystemExit("notches must be in 1..=10")
ui = UInput(capabilities, name="ElectroCAD UX Critic Virtual Wheel", vendor=0x1, product=0x1, version=1)
try:
    time.sleep(0.3)
    for _ in range(notches):
        ui.write(e.EV_REL, e.REL_WHEEL_HI_RES, 120 * direction)
        ui.syn()
        time.sleep(0.12)
finally:
    ui.close()
