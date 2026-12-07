#!/usr/bin/env python3
"""Emit the documented REL_WHEEL_HI_RES input and record its exact parameters."""
import subprocess
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
import driver

direction = int(sys.argv[1])
notches = int(sys.argv[2])
subprocess.run([sys.executable, str(Path(__file__).with_name('virtual_wheel.py')), str(direction), str(notches)], check=True)
driver.log('virtual wheel device closed', event_type='REL_WHEEL_HI_RES', value_per_notch=120 * direction, notches=notches, direction='down' if direction < 0 else 'up')
