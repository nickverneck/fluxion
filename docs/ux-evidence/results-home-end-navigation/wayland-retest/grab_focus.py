#!/usr/bin/env python3
"""Record an AT-SPI grab-focus action for a named Workbench control."""
import sys
from driver import find, log, row

if len(sys.argv) != 2:
    raise SystemExit("usage: grab_focus.py ACCESSIBLE_NAME")
name = sys.argv[1]
node = find(name)
component = node.get_component_iface()
if component is None:
    raise SystemExit(f"control has no Component interface: {name}")
ok = bool(component.grab_focus())
state = row(node)
log("atspi-grab-focus", target=name, ok=ok, node=state)
if not ok or not state.get("states", {}).get("focused"):
    raise SystemExit(f"focus did not land on {name}: {state}")
